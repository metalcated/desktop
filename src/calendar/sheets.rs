//! What opens over the calendar: an event's card, the questions, and adding an account, a
//! calendar by link or one on this device.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable as _, FontWeight, MouseButton,
    Pixels, Point, SharedString, Stateful, Task, Window, div,
};
use mirador_calendar::book::{COLORS, Calendar, Kind, Seen, Source};
use mirador_calendar::dav::{Failure, feed_address};
use mirador_calendar::event::{Answer, Privacy};
use mirador_calendar::jiff::civil::Date;
use mirador_calendar::object::{Change, Scope};
use mirador_calendar::time::{self, When, Zone};

use super::desk::{Found, Look, With, here};
use super::editor::Editor;
use super::net::Search;
use super::pane::{Login, Pane, PaneEvent, stop, zone_name};
use super::popup::Run;
use super::side::calendar_title;
use super::signin::Provider;
use super::{prefs, words};
use crate::a11y::Accessible as _;
use crate::input::{InputEvent, TextInput};
use crate::theme::{Theme, c};
use crate::ui::{
    ButtonKind, OwnPress as _, Press as _, button, dialog_buttons, dp, icon, icon_button, meta,
    shadow, to_screen,
};

/// Google's page to make an app password, and the steps to one.
const APP_PASSWORDS: &str = "https://myaccount.google.com/apppasswords";
const APP_PASSWORD_STEPS: &str =
    "https://github.com/metalcated/mirador-desktop/blob/main/docs/app-passwords.md#gmail";
/// Where Google Calendar has each calendar's secret link.
const GOOGLE_SETTINGS: &str = "https://calendar.google.com/calendar/r/settings";
/// Google's mail server, by which an address of another domain is known to be Google's.
const GMAIL: &str = "imap.gmail.com";

pub enum Sheet {
    Card(Box<Card>),
    Editor(Box<Editor>),
    Ask(Ask),
    Add(Box<Add>),
}

impl Sheet {
    pub fn focus(&self) -> FocusHandle {
        match self {
            Sheet::Card(card) => card.focus.clone(),
            Sheet::Editor(editor) => editor.focus.clone(),
            Sheet::Ask(ask) => ask.focus.clone(),
            Sheet::Add(add) => add.focus.clone(),
        }
    }
}

/// An event, opened where it was pressed.
pub struct Card {
    pub seen: Seen,
    at: Point<Pixels>,
    focus: FocusHandle,
}

struct Choice {
    label: SharedString,
    kind: ButtonKind,
    danger: bool,
    run: Run,
}

/// A question with its answers. Esc, and a press outside, is no answer.
pub struct Ask {
    title: SharedString,
    body: Option<SharedString>,
    choices: Vec<Choice>,
    /// Only something to know: one button closes it.
    notice: bool,
    focus: FocusHandle,
}

impl Ask {
    pub fn new(title: SharedString, cx: &mut Context<Pane>) -> Self {
        Ask {
            title,
            body: None,
            choices: Vec::new(),
            notice: false,
            focus: cx.focus_handle(),
        }
    }

    pub fn notice(title: SharedString, body: SharedString, cx: &mut Context<Pane>) -> Self {
        Ask {
            notice: true,
            ..Ask::new(title, cx).body(body)
        }
    }

    pub fn body(mut self, body: SharedString) -> Self {
        self.body = Some(body);
        self
    }

    pub fn choice(
        mut self,
        label: SharedString,
        run: impl Fn(&mut Pane, &mut Window, &mut Context<Pane>) + 'static,
    ) -> Self {
        // The first is the likeliest: the accent's.
        let kind = if self.choices.is_empty() {
            ButtonKind::Primary
        } else {
            ButtonKind::Secondary
        };
        self.choices.push(Choice {
            label,
            kind,
            danger: false,
            run: Rc::new(run),
        });
        self
    }

    /// An answer that takes something away.
    pub fn danger(
        mut self,
        label: SharedString,
        run: impl Fn(&mut Pane, &mut Window, &mut Context<Pane>) + 'static,
    ) -> Self {
        self.choices.push(Choice {
            label,
            kind: ButtonKind::Secondary,
            danger: true,
            run: Rc::new(run),
        });
        self
    }
}

/// What is being added, or signed in to again.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Which kind of calendar.
    Kind,
    /// An account: with a mail account's sign-in, or one typed.
    Account,
    /// A Google account, with an app password.
    Google,
    Link,
    /// One calendar of a Google account, by its secret link.
    GoogleLink,
    Here,
    /// An account there already is: its server, who signs in, and the password.
    Edit(String),
    /// The password of an account there already is.
    Again {
        source: String,
        user: String,
    },
    /// An account whose provider has a page to sign in to.
    Browser {
        provider: Provider,
        /// The account and who signs in to it, when it is there already.
        again: Option<(String, String)>,
        hint: Option<String>,
    },
    Rename(String),
}

pub struct Add {
    pub step: Step,
    pub server: Entity<TextInput>,
    pub user: Entity<TextInput>,
    pub password: Entity<TextInput>,
    pub link: Entity<TextInput>,
    pub name: Entity<TextInput>,
    color: u32,
    pub busy: bool,
    pub error: Option<SharedString>,
    focus: FocusHandle,
    /// The page the browser has open for the sign-in.
    page: Option<String>,
    _find: Option<Task<()>>,
    _subs: Vec<gpui::Subscription>,
}

/// The dialog every sheet but the card is: a scrim, and a panel in the middle.
pub(super) fn dialog(
    id: &'static str,
    title: SharedString,
    width: f32,
    focus: &FocusHandle,
    t: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Dialog)
        .aria_label(title)
        .track_focus(focus)
        .tab_group()
        .w(dp(width))
        .max_w(gpui::relative(0.94))
        .flex()
        .flex_col()
        .rounded(dp(18.))
        .bg(t.raised)
        .border_1()
        .border_color(t.border_strong)
        .shadow(vec![shadow(
            c(0x000000, if t.dark { 0.6 } else { 0.2 }),
            30.,
            80.,
            -10.,
        )])
        .occlude()
        .own_press()
}

pub(super) fn heading(text: SharedString, t: &Theme) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(dp(20.))
        .line_height(dp(25.))
        .text_color(t.text)
        .child(text)
}

/// A text field in its frame, its edge the accent's while it has the keyboard.
pub(super) fn field(input: &Entity<TextInput>, t: &Theme, window: &Window, cx: &App) -> Div {
    let focused = input.focus_handle(cx).is_focused(window);
    div()
        .min_w(dp(0.))
        .px(dp(11.))
        .py(dp(6.))
        .rounded(dp(9.))
        .bg(t.hover)
        .border_1()
        .border_color(if focused { t.focus } else { t.control_edge })
        .child(input.clone())
}

pub(super) fn input(
    placeholder: SharedString,
    label: SharedString,
    text: &str,
    t: &Theme,
    cx: &mut Context<Pane>,
) -> Entity<TextInput> {
    let (t, text) = (*t, text.to_string());
    cx.new(|cx| {
        let mut input = TextInput::new(cx, &placeholder, t.text3, t.violet);
        input.tab_moves_focus();
        input.set_label(label);
        let end = text.len();
        input.set(text, end, cx);
        input
    })
}

impl Pane {
    pub(super) fn push_sheet(
        &mut self,
        sheet: Sheet,
        focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sheets.push(sheet);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn open_ask(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let focus = ask.focus.clone();
        self.push_sheet(Sheet::Ask(ask), focus, window, cx);
    }

    /// Closes the sheet on top. An editor with changes asks first.
    pub(super) fn close_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Sheet::Editor(editor)) = self.sheets.last()
            && editor.changed(cx)
        {
            let ask = Ask::new(t!("calendar-discard-title"), cx)
                .body(t!("calendar-discard-body"))
                .danger(t!("calendar-discard"), |this, window, cx| {
                    this.sheets.pop();
                    this.take_focus(window, cx);
                });
            return self.open_ask(ask, window, cx);
        }
        self.sheets.pop();
        self.take_focus(window, cx);
        cx.notify();
    }

    /// ⌘↩: what the sheet's main button does.
    pub(super) fn sheet_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.sheets.last() {
            Some(Sheet::Editor(_)) => self.save_editor(window, cx),
            Some(Sheet::Add(_)) => self.add_go(window, cx),
            _ => {}
        }
    }

    pub(super) fn close_card(&mut self) {
        self.sheets.retain(|s| !matches!(s, Sheet::Card(_)));
    }

    pub(super) fn sheet_view(
        &self,
        n: usize,
        t: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sheet = &self.sheets[n];
        if let Sheet::Card(card) = sheet {
            return self.card_view(card, t, cx);
        }
        let panel = match sheet {
            Sheet::Editor(editor) => self.editor_view(editor, t, window, cx),
            Sheet::Ask(ask) => self.ask_view(ask, t, cx),
            Sheet::Add(add) => self.add_view(add, t, window, cx),
            Sheet::Card(_) => unreachable!("drawn above"),
        };
        div()
            .id(("calendar-scrim", n))
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(t.scrim)
            .occlude()
            // Not while an account or a calendar is added: what is typed stays, and Cancel
            // or Esc closes it.
            .when(!matches!(sheet, Sheet::Add(_)), |d| {
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_sheet(window, cx)),
                )
            })
            .child(panel)
            .into_any_element()
    }

    // --------------------------------------------------------------------- questions

    fn ask_view(&self, ask: &Ask, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let close = if ask.notice {
            t!("calendar-ok")
        } else {
            t!("calendar-cancel")
        };
        let cancel = stop(
            button(
                t,
                if ask.notice {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Ghost
                },
                &close,
                None,
            )
            .id("calendar-ask-cancel"),
            t,
        )
        .a11y_button(close)
        .press_soft()
        .on_click(cx.listener(|this, _, window, cx| {
            this.sheets.pop();
            this.take_focus(window, cx);
            cx.notify();
        }))
        .into_any_element();
        let choices = ask.choices.iter().enumerate().map(|(n, choice)| {
            let run = choice.run.clone();
            let kind = match choice.kind {
                ButtonKind::Primary => ButtonKind::Primary,
                _ => ButtonKind::Secondary,
            };
            let face = button(t, kind, &choice.label, None);
            let face = if choice.danger {
                face.text_color(t.error)
            } else {
                face
            };
            stop(face.id(("calendar-ask", n)), t)
                .a11y_button(choice.label.clone())
                .press_soft()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.sheets.pop();
                    this.take_focus(window, cx);
                    run(this, window, cx);
                    cx.notify();
                }))
                .into_any_element()
        });
        let choices: Vec<AnyElement> = choices.collect();
        let many = choices.len() > 1;
        dialog("calendar-question", ask.title.clone(), 440., &ask.focus, t)
            .role(gpui::Role::AlertDialog)
            .when_some(ask.body.clone(), |d, body| d.aria_description(body))
            .gap(dp(12.))
            .p(dp(22.))
            .child(heading(ask.title.clone(), t))
            .children(
                ask.body
                    .clone()
                    .map(|body| div().text_color(t.text2).child(body)),
            )
            .map(|d| {
                if many {
                    // Several answers: each on a line of its own, then Cancel.
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(dp(8.))
                            .pt(dp(2.))
                            .children(choices.into_iter().map(|c| div().flex().child(c)))
                            .child(div().flex().child(cancel)),
                    )
                } else {
                    d.child(dialog_buttons(None, std::iter::once(cancel).chain(choices)))
                }
            })
            .into_any_element()
    }

    pub(super) fn ask_delete(&mut self, seen: Seen, window: &mut Window, cx: &mut Context<Self>) {
        let title = words::title(&seen.at.event.title).to_string();
        let (repeats, tells) = (seen.at.id.is_some(), self.tells_guests(&seen, cx));
        let run = move |scope: Scope| {
            let seen = seen.clone();
            move |this: &mut Pane, _: &mut Window, cx: &mut Context<Pane>| {
                let change = Change::Remove {
                    id: seen.at.id.clone(),
                    scope,
                };
                this.close_card();
                this.picked = None;
                this.undo = None;
                let done = this
                    .desk
                    .update(cx, |desk, cx| desk.change(&seen.key, change, cx));
                if let Err(why) = done {
                    this.say(format!("{why:#}").into(), cx);
                }
            }
        };
        let ask = Ask::new(t!("calendar-delete-title", title = title), cx);
        let ask = if repeats {
            ask.danger(t!("calendar-scope-one"), run(Scope::One))
                .danger(t!("calendar-scope-following"), run(Scope::Following))
                .danger(t!("calendar-scope-all"), run(Scope::All))
        } else {
            ask.danger(t!("calendar-delete"), run(Scope::All))
        };
        let ask = if tells {
            ask.body(t!("calendar-guests-cancelled"))
        } else {
            ask
        };
        self.open_ask(ask, window, cx);
    }

    // ---------------------------------------------------------------------- the card

    pub(super) fn open_card(
        &mut self,
        seen: Seen,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picked = Some(seen.clone());
        let focus = cx.focus_handle();
        let card = Card {
            seen,
            at,
            focus: focus.clone(),
        };
        self.push_sheet(Sheet::Card(Box::new(card)), focus, window, cx);
    }

    pub(super) fn write_guests(&mut self, seen: &Seen, cx: &mut Context<Self>) {
        let mine = self.desk.read(cx).mine(&seen.key.calendar);
        let event = &seen.at.event;
        let to = event
            .guests
            .iter()
            .map(|g| g.person.email.clone())
            .chain(event.organizer.iter().map(|o| o.email.clone()))
            .filter(|email| {
                email.contains('@') && !mine.iter().any(|m| m.eq_ignore_ascii_case(email))
            })
            .fold(Vec::new(), |mut all: Vec<String>, email| {
                if !all.iter().any(|e| e.eq_ignore_ascii_case(&email)) {
                    all.push(email);
                }
                all
            });
        let subject = words::title(&event.title).to_string();
        cx.emit(PaneEvent::Write { to, subject });
    }

    fn card_view(&self, card: &Card, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let here = here();
        let seen = &card.seen;
        let event = &seen.at.event;
        let color = c(self.color_of(seen, cx), 1.);
        let desk = self.desk.read(cx);
        let mine = desk.mine(&seen.key.calendar);
        let answer = event.my_answer(&mine);
        let waits = desk.book().waits(&seen.key);
        let calendar = desk
            .book()
            .calendar(&seen.key.calendar)
            .map(calendar_title)
            .unwrap_or_default();
        let (edits, removes) = (self.can_edit(seen, cx), self.can_remove(seen, cx));
        let title = words::title(&event.title);
        let row = |name: &str, text: SharedString| {
            div()
                .flex()
                .gap(dp(10.))
                .child(div().flex_none().pt(dp(2.)).child(icon(name, 14., t.text3)))
                .child(div().flex_1().min_w(dp(0.)).text_color(t.text2).child(text))
        };
        // On its own clock too, where that is not the one here.
        let elsewhere = match &event.start {
            When::At(at, Zone::Named(name)) => time::known(name)
                .filter(|zone| time::moment(*at, zone) != time::moment(*at, &here))
                .map(|zone| {
                    let time = words::clock(seen.at.start.to_zoned(zone.clone()).time());
                    t!("calendar-elsewhere", time = time, zone = zone_name(&zone))
                }),
            _ => None,
        };
        let rule = event
            .rule
            .as_ref()
            .map(|rule| words::rule(rule, event.start.civil().date()));
        let rule = rule.or_else(|| seen.at.id.is_some().then(|| t!("calendar-repeats")));
        let whole = event.start.is_day();
        let alarms: Vec<String> = event
            .alarms
            .iter()
            .map(|m| words::alarm(*m, whole).to_string())
            .collect();
        let join = event.join().map(|link| {
            stop(
                button(t, ButtonKind::Primary, &t!("calendar-join"), None).id("calendar-join"),
                t,
            )
            .a11y_button(t!("calendar-join"))
            .press_soft()
            .on_click(move |_, _, cx| cx.open_url(&link))
        });
        let head_button = |name: &str, id: &'static str, label: SharedString| {
            stop(icon_button(t, name).id(id), t)
                .role(gpui::Role::Button)
                .labelled_tip(t.dark, label, "")
                .press(t)
        };
        let (edit, delete, more) = (seen.clone(), seen.clone(), seen.clone());
        let head = div()
            .flex()
            .items_center()
            .gap(dp(2.))
            .child(div().size(dp(11.)).rounded(dp(3.)).bg(color))
            .child(
                div()
                    .flex_1()
                    .min_w(dp(0.))
                    .truncate()
                    .pl(dp(7.))
                    .text_size(dp(11.5))
                    .text_color(t.text2)
                    .child(calendar),
            )
            .when(edits, |d| {
                d.child(
                    head_button("pencil", "calendar-card-edit", t!("calendar-edit")).on_click(
                        cx.listener(move |this, _, window, cx| this.edit(edit.clone(), window, cx)),
                    ),
                )
            })
            .when(removes, |d| {
                d.child(
                    head_button("trash", "calendar-card-delete", t!("calendar-delete")).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.ask_delete(delete.clone(), window, cx)
                        }),
                    ),
                )
            })
            .child(
                head_button("more", "calendar-card-more", t!("calendar-more-actions")).on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        this.event_menu(more.clone(), event.position(), window, cx)
                    }),
                ),
            )
            .child(
                head_button("x", "calendar-card-close", t!("calendar-close"))
                    .on_click(cx.listener(|this, _, window, cx| this.close_sheet(window, cx))),
            );
        let organizer = event.organizer.as_ref();
        let guests = event.guests.iter().map(|guest| {
            let whose = organizer.is_some_and(|o| o.is(&guest.person.email));
            let (name, tint) = match guest.answer {
                Answer::Yes => ("circle-check", t.mint),
                Answer::No => ("ban", t.rose),
                Answer::Maybe => ("circle-ellipsis", t.amber),
                Answer::None => ("circle-ellipsis", t.text3),
            };
            let said = if whose {
                t!("calendar-organizer")
            } else {
                words::answer(guest.answer)
            };
            div()
                .flex()
                .items_center()
                .gap(dp(7.))
                .child(icon(name, 13., tint))
                .child(
                    div()
                        .flex_1()
                        .min_w(dp(0.))
                        .truncate()
                        .child(guest.person.shown().to_string()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(dp(11.))
                        .text_color(t.text3)
                        .child(said),
                )
        });
        let guests: Vec<_> = guests.collect();
        let who = event.organizer.as_ref().map(|o| o.shown().to_string());
        let note = who.map(|who| words::answer_note(&who, desk.tells(&seen.key.calendar, event)));
        let answers = answer.filter(|_| removes && !event.cancelled).map(|now| {
            let choices = [
                (Answer::Yes, t!("calendar-accept")),
                (Answer::Maybe, t!("calendar-maybe")),
                (Answer::No, t!("calendar-decline")),
            ];
            div()
                .flex()
                .flex_wrap()
                .gap(dp(6.))
                .children(choices.into_iter().enumerate().map(|(n, (answer, label))| {
                    let seen = seen.clone();
                    let on = now == answer;
                    let kind = if on {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    };
                    stop(button(t, kind, &label, None).id(("calendar-answer", n)), t)
                        .role(gpui::Role::RadioButton)
                        .aria_label(label)
                        .aria_selected(on)
                        .press_soft()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.answer(&seen, answer, window, cx)
                        }))
                }))
                .children(note.map(|note| div().w_full().child(meta(note, t.text3))))
        });
        let notes = event.notes.trim();
        let panel = div()
            .id("calendar-card")
            .role(gpui::Role::Dialog)
            .aria_label(title.clone())
            .track_focus(&card.focus)
            .tab_group()
            .occlude()
            .own_press()
            .w(dp(350.))
            .max_h(dp((self.size.1 - 24.).max(200.)))
            .flex()
            .flex_col()
            .rounded(dp(14.))
            .bg(t.raised)
            .border_1()
            .border_color(t.border_strong)
            .shadow(vec![shadow(
                c(0x000000, if t.dark { 0.5 } else { 0.18 }),
                16.,
                44.,
                -8.,
            )])
            .child(
                div()
                    .flex_none()
                    .pl(dp(16.))
                    .pr(dp(8.))
                    .pt(dp(8.))
                    .child(head),
            )
            .child(
                div()
                    .id("calendar-card-in")
                    .flex_1()
                    .min_h(dp(0.))
                    .overflow_y_scroll()
                    .px(dp(16.))
                    .pt(dp(4.))
                    .pb(dp(16.))
                    .flex()
                    .flex_col()
                    .gap(dp(9.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(dp(16.))
                            .line_height(dp(21.))
                            .when(event.cancelled, |d| d.line_through())
                            .child(title),
                    )
                    .when(event.cancelled, |d| {
                        d.child(div().text_color(t.error).child(t!("calendar-cancelled")))
                    })
                    .child(row("clock", words::span(&seen.at, &here).into()))
                    .children(
                        elsewhere.map(|said| div().pl(dp(24.)).text_color(t.text3).child(said)),
                    )
                    .children(rule.map(|said| row("reload", said)))
                    .when(!event.place.trim().is_empty(), |d| {
                        d.child(row("map-pin", event.place.trim().to_string().into()))
                    })
                    .when(!event.link.trim().is_empty() && join.is_none(), |d| {
                        let link = event.link.trim().to_string();
                        let web = link.starts_with("https://") || link.starts_with("http://");
                        let said: SharedString = link.clone().into();
                        d.child(
                            div()
                                .id("calendar-link")
                                .flex()
                                .gap(dp(10.))
                                .child(div().pt(dp(2.)).child(icon("link", 14., t.text3)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(dp(0.))
                                        .text_color(if web { t.violet } else { t.text2 })
                                        .child(said.clone()),
                                )
                                .when(web, |d| {
                                    d.role(gpui::Role::Link)
                                        .aria_label(said)
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| cx.open_url(&link))
                                }),
                        )
                    })
                    .when(!alarms.is_empty(), |d| {
                        d.child(row("bell", alarms.join(", ").into()))
                    })
                    .when(event.privacy != Privacy::Public, |d| {
                        d.child(row(
                            "lock",
                            if event.privacy == Privacy::Private {
                                t!("calendar-private")
                            } else {
                                t!("calendar-confidential")
                            },
                        ))
                    })
                    .when(event.free, |d| {
                        d.child(row("calendar", t!("calendar-free")))
                    })
                    .when(!event.categories.is_empty(), |d| {
                        d.child(row("tag", event.categories.join(", ").into()))
                    })
                    .when(!guests.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .gap(dp(10.))
                                .child(div().pt(dp(2.)).child(icon("users", 14., t.text3)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(dp(0.))
                                        .flex()
                                        .flex_col()
                                        .gap(dp(3.))
                                        .children(guests),
                                ),
                        )
                    })
                    .when(!notes.is_empty(), |d| {
                        d.child(row("align-left", notes.to_string().into()))
                    })
                    .when(waits, |d| {
                        d.child(row("clock-arrow-up", t!("calendar-waits")))
                    })
                    .children(join.map(|join| div().flex().child(join)))
                    .children(answers),
            );
        // Beside the pointer, not under it.
        let at = gpui::point(card.at.x + to_screen(10.), card.at.y - to_screen(20.));
        div()
            .id("calendar-card-out")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_sheet(window, cx)),
            )
            .child(
                gpui::anchored()
                    .position(at)
                    .snap_to_window_with_margin(to_screen(12.))
                    .child(panel),
            )
            .into_any_element()
    }

    // ---------------------------------------------------------------- adding calendars

    pub(super) fn open_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_step(Step::Kind, window, cx);
    }

    pub(super) fn open_add_google(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_step(Step::Google, window, cx);
    }

    pub(super) fn open_add_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_step(Step::Here, window, cx);
    }

    pub(super) fn open_sign_in(
        &mut self,
        source: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = self.desk.read(cx).book().source(source).map(|s| &s.kind);
        let Some((kind, user)) = kind.and_then(|k| Some((k, k.user()?.to_string()))) else {
            return;
        };
        if let Some(provider) = Provider::of(kind) {
            let step = Step::Browser {
                provider,
                again: Some((source.to_string(), user.clone())),
                hint: Some(user),
            };
            self.open_step(step, window, cx);
            return self.open_page(cx);
        }
        let step = Step::Again {
            source: source.to_string(),
            user,
        };
        self.open_step(step, window, cx);
    }

    /// An account's server, user and password, to change.
    pub(super) fn open_edit_account(
        &mut self,
        source: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = self.desk.read(cx).book().source(source).map(|s| &s.kind);
        let Some(Kind::Dav { address, user, .. }) = kind else {
            return;
        };
        let (server, user) = (server_shown(address).to_string(), user.clone());
        self.open_step(Step::Edit(source.to_string()), window, cx);
        if let Some(Sheet::Add(add)) = self.sheets.last() {
            for (field, text) in [(&add.server, server), (&add.user, user)] {
                field.update(cx, |input, cx| {
                    let end = text.len();
                    input.set(text, end, cx);
                });
            }
        }
    }

    /// An account whose address is one calendar's shows all it has from now on. Looked for
    /// in its sheet, which stays when they are not found.
    pub(super) fn show_whole_account(
        &mut self,
        source: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self.desk.read(cx).book().source(source).cloned();
        let Some(Source {
            kind: Kind::Dav {
                home, user, mail, ..
            },
            name,
            ..
        }) = found
        else {
            return;
        };
        self.open_edit_account(source, window, cx);
        let look = Look {
            search: Search {
                typed: home,
                hosts: Vec::new(),
            },
            user,
            name,
            with: mail.map_or_else(|| With::Kept(source.to_string()), With::Mail),
            whole: true,
        };
        self.look(look, Some(source.to_string()), window, cx);
    }

    /// What the account's sheet has: saved as it is when only the password is new, looked
    /// for first when it is another place.
    fn save_account(
        &mut self,
        source: String,
        server: String,
        user: String,
        password: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let desk = self.desk.read(cx);
        let (kind, name) = match desk.book().source(&source) {
            Some(found) => (found.kind.clone(), found.name.clone()),
            None => return self.done_adding(window, cx),
        };
        let waiting = desk.book().has_waiting(&source);
        let Kind::Dav {
            address,
            home,
            user: was,
            mail,
        } = kind
        else {
            return;
        };
        if user.is_empty() {
            return self.add_error(t!("calendar-need-user"), cx);
        }
        if server.is_empty() && !user.contains('@') {
            return self.add_error(t!("calendar-need-server"), cx);
        }
        if server == server_shown(&address) && user == was {
            if !password.is_empty() {
                self.desk
                    .update(cx, |desk, cx| desk.set_password(&source, password, cx));
            }
            return self.done_adding(window, cx);
        }
        let typed = if server.is_empty() {
            user.clone()
        } else {
            server
        };
        let host = |url: &str| {
            let url = mirador_calendar::Url::parse(url).ok()?;
            url.host_str().map(str::to_string)
        };
        let to = mirador_calendar::dav::addresses(&typed, &[]);
        let to = to.first().and_then(|url| host(url.as_str()));
        let same = to.is_some() && (to == host(&address) || to == host(&home));
        if !same && waiting {
            return self.add_error(t!("calendar-waits-there"), cx);
        }
        let with = if !password.is_empty() {
            With::Typed(password)
        } else if !same || user != was {
            // The one there is, is for that server and that user.
            return self.add_error(t!("calendar-need-password"), cx);
        } else {
            mail.map_or_else(|| With::Kept(source.clone()), With::Mail)
        };
        let look = Look {
            search: Search {
                typed,
                hosts: Vec::new(),
            },
            user,
            name,
            with,
            whole: false,
        };
        self.look(look, Some(source), window, cx);
    }

    pub(super) fn open_rename(
        &mut self,
        calendar: &Calendar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_step(Step::Rename(calendar.id.clone()), window, cx);
        if let Some(Sheet::Add(add)) = self.sheets.last() {
            let name = calendar.name.clone();
            add.name.update(cx, |input, cx| {
                let end = name.len();
                input.set(name, end, cx);
                input.select_all_text(cx);
            });
        }
    }

    fn open_step(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.theme();
        let hint = match step {
            Step::Edit(_) => t!("calendar-password-kept"),
            _ => SharedString::default(),
        };
        let secret = input(hint, t!("calendar-password"), "", &t, cx);
        secret.update(cx, |input, _| input.set_secret(true));
        let used: Vec<u32> = self
            .desk
            .read(cx)
            .book()
            .calendars()
            .iter()
            .map(|c| c.color)
            .collect();
        let color = COLORS.into_iter().find(|c| !used.contains(c));
        let add = Add {
            step: step.clone(),
            server: input(
                t!("calendar-server-example"),
                t!("calendar-server"),
                "",
                &t,
                cx,
            ),
            user: input(t!("calendar-user-example"), t!("calendar-user"), "", &t, cx),
            password: secret,
            link: input("https://".into(), t!("calendar-link"), "", &t, cx),
            name: input(
                t!("calendar-name-example"),
                t!("calendar-calendar-name"),
                "",
                &t,
                cx,
            ),
            color: color.unwrap_or(COLORS[0]),
            busy: false,
            error: None,
            focus: cx.focus_handle(),
            page: None,
            _find: None,
            _subs: Vec::new(),
        };
        let mut add = Box::new(add);
        let fields =
            [&add.server, &add.user, &add.password, &add.link, &add.name].map(Clone::clone);
        add._subs = fields
            .iter()
            .map(|field| {
                cx.subscribe_in(field, window, |this, _, event, window, cx| match event {
                    InputEvent::Enter => this.add_go(window, cx),
                    InputEvent::Changed => {
                        if let Some(Sheet::Add(add)) = this.sheets.last_mut() {
                            add.error = None;
                        }
                        cx.notify();
                    }
                    _ => {}
                })
            })
            .collect();
        let focus = first_field(&add, cx);
        self.push_sheet(Sheet::Add(add), focus, window, cx);
        self.name_fields(cx);
    }

    /// Whether what a step signs in to takes an app password of Google's.
    fn by_app_password(&self, step: &Step, cx: &App) -> bool {
        let source = match step {
            Step::Google => return true,
            Step::Again { source, .. } => self.desk.read(cx).book().source(source),
            _ => None,
        };
        source.is_some_and(|source| source.kind.by_app_password())
    }

    /// Names the fields for a screen reader as the step shown does.
    fn name_fields(&self, cx: &mut Context<Self>) {
        let Some(Sheet::Add(add)) = self.sheets.last() else {
            return;
        };
        let user = match add.step {
            Step::Google => t!("calendar-google-address"),
            _ => t!("calendar-user"),
        };
        let password = if self.by_app_password(&add.step, cx) {
            t!("calendar-app-password")
        } else {
            t!("calendar-password")
        };
        let link = match add.step {
            Step::GoogleLink => t!("calendar-google-link"),
            _ => t!("calendar-link"),
        };
        for (field, name) in [
            (&add.user, user),
            (&add.password, password),
            (&add.link, link),
        ] {
            field.update(cx, |input, _| input.set_label(name));
        }
    }

    fn go_to_step(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Sheet::Add(add)) = self.sheets.last_mut() {
            add.step = step;
            add.error = None;
            add.page = None;
            add.busy = false;
            add._find = None;
            let focus = first_field(add, cx);
            window.focus(&focus, cx);
            self.name_fields(cx);
            cx.notify();
        }
    }

    /// What the sheet's main button does.
    pub(super) fn add_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Sheet::Add(add)) = self.sheets.last() else {
            return;
        };
        if add.busy && !matches!(add.step, Step::Browser { .. }) {
            return;
        }
        let text = |input: &Entity<TextInput>| input.read(cx).text().trim().to_string();
        let (server, user, link, name) = (
            text(&add.server),
            text(&add.user),
            text(&add.link),
            text(&add.name),
        );
        let password = add.password.read(cx).text();
        let color = add.color;
        match add.step.clone() {
            Step::Kind => {}
            Step::Google => {
                if user.is_empty() || password.is_empty() {
                    return self.add_error(t!("calendar-need-sign-in"), cx);
                }
                if !user.contains('@') {
                    return self.add_error(t!("calendar-need-whole-address"), cx);
                }
                let look = Look {
                    search: Search {
                        typed: user.clone(),
                        // Whatever its domain is, Google has it.
                        hosts: vec![GMAIL.into()],
                    },
                    name: user.clone(),
                    user,
                    with: With::Typed(password),
                    whole: false,
                };
                self.look(look, None, window, cx);
            }
            Step::Account => {
                if user.is_empty() || password.is_empty() {
                    return self.add_error(t!("calendar-need-sign-in"), cx);
                }
                if server.is_empty() && !user.contains('@') {
                    return self.add_error(t!("calendar-need-server"), cx);
                }
                let search = Search {
                    typed: if server.is_empty() {
                        user.clone()
                    } else {
                        server
                    },
                    hosts: Vec::new(),
                };
                // Its password would not do.
                if let Some(provider) = self.page_for(&search, cx) {
                    return self.sign_in_on(provider, Some(user), window, cx);
                }
                let look = Look {
                    search,
                    name: user.clone(),
                    user,
                    with: With::Typed(password),
                    whole: false,
                };
                self.look(look, None, window, cx);
            }
            Step::Edit(source) => self.save_account(source, server, user, password, window, cx),
            Step::Link | Step::GoogleLink => match feed_address(&link) {
                Some(url) => {
                    self.desk
                        .update(cx, |desk, cx| desk.add_link(&url, &name, cx));
                    self.done_adding(window, cx);
                }
                None => self.add_error(t!("calendar-need-link"), cx),
            },
            Step::Here => {
                if name.is_empty() {
                    return self.add_error(t!("calendar-need-name"), cx);
                }
                let id = self
                    .desk
                    .update(cx, |desk, cx| desk.add_here(&name, color, cx));
                prefs::edit(|p| {
                    p.calendar.get_or_insert(id);
                });
                self.done_adding(window, cx);
            }
            Step::Again { source, .. } => {
                if password.is_empty() {
                    return self.add_error(t!("calendar-need-password"), cx);
                }
                self.desk
                    .update(cx, |desk, cx| desk.set_password(&source, password, cx));
                self.done_adding(window, cx);
            }
            Step::Browser { .. } => self.open_page(cx),
            Step::Rename(id) => {
                if name.is_empty() {
                    return self.add_error(t!("calendar-need-name"), cx);
                }
                self.desk
                    .update(cx, |desk, cx| desk.set_name(&id, &name, cx));
                self.done_adding(window, cx);
            }
        }
    }

    /// Whose page opens the calendars looked for, if this copy of the app can use it.
    fn page_for(&self, search: &Search, cx: &App) -> Option<Provider> {
        let provider = provider_of(search)?;
        self.desk.read(cx).provider(provider).then_some(provider)
    }

    fn sign_in_on(
        &mut self,
        provider: Provider,
        hint: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let step = Step::Browser {
            provider,
            again: None,
            hint,
        };
        self.go_to_step(step, window, cx);
        self.open_page(cx);
    }

    /// Opens the provider's page in the browser, and waits for what comes of it. Asked
    /// again while it waits, the same page opens once more.
    fn open_page(&mut self, cx: &mut Context<Self>) {
        let Some(Sheet::Add(add)) = self.sheets.last_mut() else {
            return;
        };
        let Step::Browser {
            provider,
            again,
            hint,
        } = add.step.clone()
        else {
            return;
        };
        if let Some(page) = add.page.as_ref().filter(|_| add.busy) {
            return cx.open_url(page);
        }
        let begun = match self.desk.read(cx).begin(provider, hint.as_deref(), cx) {
            Ok(begun) => begun,
            Err(why) => return self.add_error(words::trouble(&why, provider), cx),
        };
        cx.open_url(&begun.page);
        let arrives = begun.arrives;
        let find = cx.spawn(async move |this, cx| {
            let arrived = arrives.await;
            this.update(cx, |this, cx| {
                let Some(Sheet::Add(add)) = this.sheets.last_mut() else {
                    return;
                };
                add.busy = false;
                add.page = None;
                let other = |user: &str| {
                    let again = again.as_ref();
                    again.filter(|(_, own)| !own.eq_ignore_ascii_case(user))
                };
                match arrived {
                    Ok(arrived) => match other(&arrived.user) {
                        Some((_, own)) => {
                            let said = t!("calendar-browser-other", user = own.clone());
                            this.add_error(said, cx);
                        }
                        None => {
                            this.desk
                                .update(cx, |desk, cx| desk.add_arrived(arrived, cx));
                            this.sheets.retain(|s| !matches!(s, Sheet::Add(_)));
                            cx.notify();
                        }
                    },
                    Err(why) => this.add_error(words::trouble(&why, provider), cx),
                }
            })
            .ok();
        });
        if let Some(Sheet::Add(add)) = self.sheets.last_mut() {
            add.busy = true;
            add.error = None;
            add.page = Some(begun.page);
            add._find = Some(find);
        }
        cx.notify();
    }

    /// The calendars of a mail account (`offers`): on its provider's page, or with the
    /// password of its mail.
    pub(super) fn open_offer(&mut self, login: Login, window: &mut Window, cx: &mut Context<Self>) {
        let Some(provider) = login.on else {
            self.open_step(Step::Google, window, cx);
            self.fill_user(login.user.clone(), cx);
            return self.look(login.look(), None, window, cx);
        };
        let step = Step::Browser {
            provider,
            again: None,
            hint: Some(login.email),
        };
        self.open_step(step, window, cx);
        self.open_page(cx);
    }

    /// Uses a mail account's own sign-in, or its provider's page.
    fn use_login(&mut self, login: Login, window: &mut Window, cx: &mut Context<Self>) {
        if login.on == Some(Provider::Microsoft) {
            return self.use_microsoft(login, window, cx);
        }
        if let Some(provider) = login.on {
            return self.sign_in_on(provider, Some(login.email), window, cx);
        }
        self.look(login.look(), None, window, cx);
    }

    fn fill_user(&mut self, user: String, cx: &mut Context<Self>) {
        if let Some(Sheet::Add(add)) = self.sheets.last() {
            add.user.update(cx, |input, cx| {
                let end = user.len();
                input.set(user, end, cx);
            });
        }
    }

    /// The calendars of a Microsoft account whose mail is here: with the sign-in of its mail
    /// when that was given for them too, else on Microsoft's page.
    fn use_microsoft(&mut self, login: Login, window: &mut Window, cx: &mut Context<Self>) {
        let looking = self.desk.read(cx).look_with_mail(&login.account, cx);
        let find = cx.spawn_in(window, async move |this, cx| {
            let arrived = looking.await;
            this.update_in(cx, |this, window, cx| {
                let Some(Sheet::Add(add)) = this.sheets.last_mut() else {
                    return;
                };
                add.busy = false;
                match arrived {
                    Ok(arrived) => {
                        prefs::came_with_mail(&login.account);
                        this.desk
                            .update(cx, |desk, cx| desk.add_arrived(arrived, cx));
                        this.done_adding(window, cx);
                    }
                    Err(why) if why.passes() => this.add_error(words::failure(&why), cx),
                    Err(_) => this.sign_in_on(Provider::Microsoft, Some(login.email), window, cx),
                }
            })
            .ok();
        });
        if let Some(Sheet::Add(add)) = self.sheets.last_mut() {
            add.busy = true;
            add.error = None;
            add._find = Some(find);
        }
        cx.notify();
    }

    /// Looks for an account's calendars: to add it, or as the new place of the account
    /// `moves`.
    fn look(
        &mut self,
        look: Look,
        moves: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let provider = provider_of(&look.search);
        let looking = self.desk.read(cx).find(look.clone(), cx);
        let find = cx.spawn_in(window, async move |this, cx| {
            let found = looking.await;
            this.update_in(cx, |this, window, cx| {
                let Some(Sheet::Add(add)) = this.sheets.last_mut() else {
                    return;
                };
                add.busy = false;
                match found {
                    Ok(found) => this.add_found(found, look.with, moves, cx),
                    // Google has no other server for it: at most its page to sign in on.
                    Err(Failure::Elsewhere(url)) if provider != Some(Provider::Google) => {
                        this.ask_elsewhere(url, look, moves, cx)
                    }
                    Err(why) => {
                        let google = provider == Some(Provider::Google);
                        let said = match provider {
                            Some(provider) if !why.passes() => not_opened(provider, &why),
                            _ => words::failure(&why),
                        };
                        // The mail account's password did not do: one can be typed. Google's
                        // own step says which, and has the other way in.
                        let mails = matches!(look.with, With::Mail(_));
                        let ask = google && !why.passes() || mails && why == Failure::SignIn;
                        let step = if google { Step::Google } else { Step::Account };
                        if moves.is_none() && ask && add.step != step {
                            this.go_to_step(step, window, cx);
                            this.fill_user(look.user, cx);
                            if let Some(Sheet::Add(add)) = this.sheets.last() {
                                let password = add.password.focus_handle(cx);
                                window.focus(&password, cx);
                            }
                        }
                        this.add_error(said, cx);
                    }
                }
            })
            .ok();
        });
        if let Some(Sheet::Add(add)) = self.sheets.last_mut() {
            add.busy = true;
            add.error = None;
            add._find = Some(find);
        }
        cx.notify();
    }

    fn add_found(
        &mut self,
        found: Found,
        with: With,
        moves: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let password = match with {
            With::Typed(password) => Some(password),
            With::Mail(account) => {
                prefs::came_with_mail(&account);
                None
            }
            With::Kept(_) => None,
        };
        let done = self.desk.update(cx, |desk, cx| match &moves {
            Some(source) => desk.move_account(source, &found, password, cx),
            None => {
                desk.add_account(&found, password, cx);
                true
            }
        });
        if !done {
            return self.add_error(t!("calendar-here-already"), cx);
        }
        // Back to the calendar, which gets the keyboard as the sheet goes (`Pane::frame`).
        self.sheets.retain(|s| !matches!(s, Sheet::Add(_)));
        cx.notify();
    }

    /// The calendars are on another site's server than the one asked: the password only goes
    /// there when the user says so.
    fn ask_elsewhere(
        &mut self,
        url: String,
        look: Look,
        moves: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let host = mirador_calendar::Url::parse(&url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| url.clone());
        let ask = Ask::new(t!("calendar-elsewhere-title", host = host.clone()), cx)
            .body(t!("calendar-elsewhere-body", host = host))
            .choice(t!("calendar-elsewhere-go"), move |this, window, cx| {
                let look = Look {
                    search: Search {
                        typed: url.clone(),
                        hosts: Vec::new(),
                    },
                    ..look.clone()
                };
                this.look(look, moves.clone(), window, cx);
            });
        self.sheets.push(Sheet::Ask(ask));
        cx.notify();
    }

    fn done_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheets.retain(|s| !matches!(s, Sheet::Add(_)));
        self.take_focus(window, cx);
        cx.notify();
    }

    fn add_error(&mut self, said: SharedString, cx: &mut Context<Self>) {
        if let Some(Sheet::Add(add)) = self.sheets.last_mut() {
            add.error = Some(said);
        }
        cx.notify();
    }

    fn add_view(
        &self,
        add: &Add,
        t: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = match &add.step {
            Step::Kind => t!("calendar-add"),
            Step::Account => t!("calendar-add-account"),
            Step::Google | Step::GoogleLink => t!("calendar-add-google"),
            Step::Link => t!("calendar-add-link"),
            Step::Here => t!("calendar-add-here"),
            Step::Edit(_) => t!("calendar-edit-account"),
            Step::Again { .. } => t!("calendar-sign-in"),
            Step::Browser { provider, .. } => {
                t!("calendar-browser-title", provider = provider.name())
            }
            Step::Rename(_) => t!("calendar-rename"),
        };
        let labelled = |label: SharedString, input: &Entity<TextInput>| {
            div()
                .flex()
                .flex_col()
                .gap(dp(5.))
                .child(crate::ui::meta(label, t.text2))
                .child(field(input, t, window, cx))
        };
        let note = |text: SharedString| crate::ui::meta(text, t.text3);
        let body: Vec<AnyElement> = match &add.step {
            Step::Kind => {
                let mut rows = Vec::new();
                let desk = self.desk.read(cx);
                let can = |provider: &Provider| desk.provider(*provider);
                // Without a page of Google's, an app password opens its calendars.
                let shows = |provider: &Provider| *provider == Provider::Google || can(provider);
                let pages = [Provider::Microsoft, Provider::Google].into_iter();
                let pages: Vec<(Provider, bool)> =
                    pages.filter(shows).map(|p| (p, can(&p))).collect();
                let logins = self.logins.iter();
                let logins = logins.filter(|l| l.on.as_ref().is_none_or(can));
                for (n, login) in logins.enumerate() {
                    let with = login.clone();
                    rows.push(
                        kind_row(
                            ("calendar-login", n),
                            login.provider().map_or_else(|| glyph("mail", t), logo),
                            login.email.clone().into(),
                            t!("calendar-use-login"),
                            t,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.use_login(with.clone(), window, cx)
                        }))
                        .into_any_element(),
                    );
                }
                for (n, (provider, page)) in pages.into_iter().enumerate() {
                    let (label, about) = match provider {
                        Provider::Microsoft => (
                            t!("calendar-add-microsoft"),
                            t!("calendar-add-microsoft-about"),
                        ),
                        Provider::Google => {
                            (t!("calendar-add-google"), t!("calendar-add-google-about"))
                        }
                    };
                    rows.push(
                        kind_row(("calendar-page", n), logo(provider), label, about, t)
                            .on_click(cx.listener(move |this, _, window, cx| match page {
                                true => this.sign_in_on(provider, None, window, cx),
                                false => this.go_to_step(Step::Google, window, cx),
                            }))
                            .into_any_element(),
                    );
                }
                let other = [
                    (
                        "users",
                        t!("calendar-add-account"),
                        t!("calendar-add-account-about"),
                        Step::Account,
                    ),
                    (
                        "link",
                        t!("calendar-add-link"),
                        t!("calendar-add-link-about"),
                        Step::Link,
                    ),
                    (
                        "calendar",
                        t!("calendar-add-here"),
                        t!("calendar-add-here-about"),
                        Step::Here,
                    ),
                ];
                for (n, (name, label, about, step)) in other.into_iter().enumerate() {
                    rows.push(
                        kind_row(("calendar-kind", n), glyph(name, t), label, about, t)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.go_to_step(step.clone(), window, cx)
                            }))
                            .into_any_element(),
                    );
                }
                rows
            }
            Step::Account => vec![
                labelled(t!("calendar-user"), &add.user).into_any_element(),
                labelled(t!("calendar-password"), &add.password).into_any_element(),
                labelled(t!("calendar-server"), &add.server).into_any_element(),
                note(t!("calendar-account-note")).into_any_element(),
            ],
            Step::Google => {
                let page = self.desk.read(cx).provider(Provider::Google);
                let mut rows = vec![
                    app_password_note(t),
                    labelled(t!("calendar-google-address"), &add.user).into_any_element(),
                    labelled(t!("calendar-app-password"), &add.password).into_any_element(),
                ];
                if page {
                    rows.push(
                        other_way("calendar-google-page", t!("calendar-google-page"), t)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sign_in_on(Provider::Google, None, window, cx)
                            }))
                            .into_any_element(),
                    );
                }
                rows.push(
                    other_way("calendar-google-by-link", t!("calendar-google-by-link"), t)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.go_to_step(Step::GoogleLink, window, cx)
                        }))
                        .into_any_element(),
                );
                rows
            }
            Step::GoogleLink => vec![
                crate::ui::callout(
                    t,
                    t.violet,
                    t!("calendar-google-link-note"),
                    Some(page_button(
                        "calendar-google-settings",
                        t!("calendar-google-settings"),
                        GOOGLE_SETTINGS,
                        t,
                    )),
                )
                .into_any_element(),
                labelled(t!("calendar-google-link"), &add.link).into_any_element(),
                labelled(t!("calendar-calendar-name"), &add.name).into_any_element(),
            ],
            Step::Edit(_) => vec![
                labelled(t!("calendar-server-address"), &add.server).into_any_element(),
                note(t!("calendar-server-note")).into_any_element(),
                labelled(t!("calendar-user"), &add.user).into_any_element(),
                labelled(t!("calendar-password"), &add.password).into_any_element(),
            ],
            Step::Link => vec![
                labelled(t!("calendar-link"), &add.link).into_any_element(),
                labelled(t!("calendar-calendar-name"), &add.name).into_any_element(),
                note(t!("calendar-link-note")).into_any_element(),
            ],
            Step::Here => {
                let swatches = COLORS.into_iter().enumerate().map(|(n, color)| {
                    let on = add.color == color;
                    stop(
                        div()
                            .id(("calendar-swatch", n))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(dp(26.))
                            .rounded_full()
                            .cursor_pointer()
                            .border_1()
                            .border_color(if on {
                                t.text
                            } else {
                                gpui::transparent_black()
                            })
                            .child(div().size(dp(18.)).rounded_full().bg(c(color, 1.))),
                        t,
                    )
                    .role(gpui::Role::RadioButton)
                    .aria_label(super::side::color_name(n))
                    .aria_selected(on)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Sheet::Add(add)) = this.sheets.last_mut() {
                            add.color = color;
                            cx.notify();
                        }
                    }))
                });
                let swatches: Vec<_> = swatches.collect();
                vec![
                    labelled(t!("calendar-calendar-name"), &add.name).into_any_element(),
                    div()
                        .id("calendar-swatches")
                        .role(gpui::Role::RadioGroup)
                        .aria_label(t!("calendar-color"))
                        .flex()
                        .gap(dp(5.))
                        .children(swatches)
                        .into_any_element(),
                    note(t!("calendar-here-note")).into_any_element(),
                ]
            }
            Step::Again { user, .. } => {
                let google = self.by_app_password(&add.step, cx);
                let password = if google {
                    t!("calendar-app-password")
                } else {
                    t!("calendar-password")
                };
                let said = div()
                    .text_color(t.text2)
                    .child(t!("calendar-sign-in-as", user = user.clone()))
                    .into_any_element();
                let mut rows = vec![said];
                rows.extend(google.then(|| app_password_note(t)));
                rows.push(labelled(password, &add.password).into_any_element());
                rows
            }
            Step::Browser { provider, .. } => vec![
                div()
                    .text_color(t.text2)
                    .child(t!("calendar-browser-body", provider = provider.name()))
                    .into_any_element(),
            ],
            Step::Rename(_) => {
                vec![labelled(t!("calendar-calendar-name"), &add.name).into_any_element()]
            }
        };
        let go = match &add.step {
            Step::Kind => None,
            Step::Rename(_) | Step::Edit(_) => Some(t!("calendar-save")),
            Step::Again { .. } => Some(t!("calendar-sign-in")),
            Step::Browser { .. } if add.busy => Some(t!("calendar-browser-open")),
            Step::Browser { .. } => Some(t!("calendar-browser-again")),
            _ => Some(t!("calendar-add-go")),
        };
        let browser = matches!(add.step, Step::Browser { .. });
        let looking = add.busy.then(|| {
            let said = if browser {
                t!("calendar-browser-waiting")
            } else {
                t!("calendar-looking")
            };
            div()
                .id("calendar-looking")
                .role(gpui::Role::Status)
                .aria_label(said.clone())
                .aria_live(gpui::Live::Polite)
                .flex()
                .items_center()
                .gap(dp(8.))
                .text_color(t.text2)
                .child(crate::ui::spinning(
                    icon("loader-circle", 14., t.violet),
                    std::time::Duration::from_millis(900),
                ))
                .child(said)
        });
        let cancel = stop(
            button(t, ButtonKind::Ghost, &t!("calendar-cancel"), None).id("calendar-add-cancel"),
            t,
        )
        .a11y_button(t!("calendar-cancel"))
        .press_soft()
        .on_click(cx.listener(|this, _, window, cx| this.close_sheet(window, cx)))
        .into_any_element();
        let go = go.map(|label| {
            stop(
                button(t, ButtonKind::Primary, &label, None).id("calendar-add-go"),
                t,
            )
            .a11y_button(label)
            .aria_disabled(add.busy && !browser)
            .when(add.busy && !browser, |d| d.opacity(0.6))
            .press_soft()
            .on_click(cx.listener(|this, _, window, cx| this.add_go(window, cx)))
            .into_any_element()
        });
        dialog("calendar-add-sheet", title.clone(), 460., &add.focus, t)
            .gap(dp(13.))
            .p(dp(22.))
            .child(heading(title, t))
            .children(body)
            .children(
                add.error
                    .as_ref()
                    .map(|error| crate::ui::error_callout(t, error, None)),
            )
            .children(looking)
            .child(dialog_buttons(None, std::iter::once(cancel).chain(go)))
            .into_any_element()
    }
}

fn glyph(name: &str, t: &Theme) -> AnyElement {
    icon(name, 18., t.text2).into_any_element()
}

/// The provider's own mark.
fn logo(provider: Provider) -> AnyElement {
    match provider {
        Provider::Microsoft => crate::ui::microsoft_logo(8.5).into_any_element(),
        Provider::Google => gpui::img(crate::ui::GOOGLE_LOGO.clone())
            .size(dp(18.))
            .into_any_element(),
    }
}

/// What Google takes in place of its own password, with the pages to make one.
fn app_password_note(t: &Theme) -> AnyElement {
    let pages = div()
        .flex()
        .flex_wrap()
        .gap(dp(8.))
        .child(page_button(
            "calendar-app-password-how",
            t!("accounts-step-by-step"),
            APP_PASSWORD_STEPS,
            t,
        ))
        .child(page_button(
            "calendar-app-password-make",
            t!("accounts-make-app-password"),
            APP_PASSWORDS,
            t,
        ))
        .into_any_element();
    crate::ui::callout(t, t.violet, t!("calendar-google-note"), Some(pages)).into_any_element()
}

/// A button that opens a page in the browser.
fn page_button(id: &'static str, label: SharedString, url: &'static str, t: &Theme) -> AnyElement {
    stop(
        button(t, ButtonKind::Secondary, &label, None)
            .child(icon("external", 12., t.text2))
            .id(id),
        t,
    )
    .role(gpui::Role::Link)
    .aria_label(label)
    .press_soft()
    .on_click(move |_, _, cx| cx.open_url(url))
    .into_any_element()
}

/// Another way to do what a step does, under its fields.
fn other_way(id: &'static str, label: SharedString, t: &Theme) -> Stateful<Div> {
    let bright = t.text;
    stop(
        div()
            .id(id)
            .flex_none()
            .self_start()
            .rounded(dp(4.))
            .text_size(dp(12.5))
            .line_height(dp(18.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.violet)
            .cursor_pointer()
            .hover(move |s| s.text_color(bright).underline())
            .child(label.clone()),
        t,
    )
    .a11y_button(label)
}

/// A kind of calendar to add: its icon, its name, and a line about it.
fn kind_row(
    id: (&'static str, usize),
    mark: AnyElement,
    label: SharedString,
    about: SharedString,
    t: &Theme,
) -> Stateful<Div> {
    let hover = t.selected;
    stop(
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(dp(12.))
            .px(dp(13.))
            .py(dp(10.))
            .rounded(dp(11.))
            .bg(t.hover)
            .border_1()
            .border_color(t.border)
            .cursor_pointer()
            .hover(move |s| s.bg(hover)),
        t,
    )
    .a11y_button(label.clone())
    .aria_description(about.clone())
    .press(t)
    .child(div().flex_none().w(dp(18.)).child(mark))
    .child(
        div()
            .flex_1()
            .min_w(dp(0.))
            .flex()
            .flex_col()
            .child(div().font_weight(FontWeight::MEDIUM).child(label))
            .child(crate::ui::meta(about, t.text2)),
    )
    .child(icon("next", 13., t.text3))
}

fn first_field(add: &Add, cx: &App) -> FocusHandle {
    match &add.step {
        Step::Kind | Step::Browser { .. } => add.focus.clone(),
        Step::Account | Step::Google => add.user.focus_handle(cx),
        Step::Edit(_) => add.server.focus_handle(cx),
        Step::Link | Step::GoogleLink => add.link.focus_handle(cx),
        Step::Again { .. } => add.password.focus_handle(cx),
        Step::Here | Step::Rename(_) => add.name.focus_handle(cx),
    }
}

/// An account's address as its sheet has it: without the place every server is asked at.
fn server_shown(address: &str) -> &str {
    address
        .strip_suffix("/.well-known/caldav")
        .unwrap_or(address)
}

/// The provider whose calendars are looked for, where they only open on its own page.
fn provider_of(search: &Search) -> Option<Provider> {
    let typed = search.typed.to_lowercase();
    let is = |names: &[&str]| {
        names.iter().any(|name| {
            typed.ends_with(name)
                || search
                    .hosts
                    .iter()
                    .any(|h| h.to_lowercase().ends_with(name))
        })
    };
    if is(&["gmail.com", "googlemail.com", "google.com"]) {
        Some(Provider::Google)
    } else if is(&[
        "outlook.com",
        "hotmail.com",
        "live.com",
        "office365.com",
        "msn.com",
    ]) {
        Some(Provider::Microsoft)
    } else {
        None
    }
}

/// Why a provider did not open its calendars to a password, and what to do instead.
fn not_opened(provider: Provider, why: &Failure) -> SharedString {
    match (provider, why) {
        (Provider::Google, Failure::SignIn) => t!("calendar-google-refused"),
        (Provider::Google, _) => t!("calendar-google-closed"),
        (Provider::Microsoft, _) => t!("calendar-microsoft"),
    }
}

/// A day as the editor's button says it.
pub(super) fn day_words(day: Date) -> String {
    words::day(day, crate::when::FULL_WEEKDAY_DAY_MONTH)
}
