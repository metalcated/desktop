//! Invitations in emails and the calendar: what the card over a conversation
//! (`reading::event_cards`) offers to do with an event, and the user's answer to who sent
//! it, by the calendar's server where that sends them, else as an email for the user to send.
//!
//! With no calendar that takes events the card does what it did before there was one here:
//! it opens the file with the system.

use gpui::prelude::*;
use gpui::{AnyElement, AnyWindowHandle, App, Context, SharedString, div};
use mirador_calendar::book::Key;
use mirador_calendar::event::{Answer, Event, Person};
use mirador_calendar::ics;
use mirador_calendar::jiff::Timestamp;
use mirador_calendar::object::{Change, Object, Scope};
use mirador_calendar::time::When;

use super::Mirador;
use super::reader_keys::AsStop as _;
use super::reading::{Fetch, message_window_of};
use crate::a11y::Accessible as _;
use crate::calendar::{self, here};
use crate::theme::Theme;
use crate::ui::{ButtonKind, Press as _, button, meta};
use crate::{invite, mail};

/// A calendar file of an email: its events as the card says them, and as a calendar keeps
/// them.
pub(super) struct Invite {
    pub events: Vec<invite::Event>,
    /// Whoever sent it asks the user to come (`METHOD:REQUEST`), rather than only telling
    /// of an event.
    asks: bool,
    /// Somebody's answer (`METHOD:REPLY`, `COUNTER`): no event to keep.
    answers: bool,
    objects: Vec<Object>,
}

impl Invite {
    pub fn read(bytes: &[u8]) -> Self {
        let events = invite::events(&String::from_utf8_lossy(bytes));
        let mut read = Invite {
            asks: false,
            answers: false,
            objects: Vec::new(),
            events,
        };
        // Nothing of a file that is none, or is larger than one is.
        if read.events.is_empty() {
            return read;
        }
        let method = ics::parse(bytes)
            .ok()
            .and_then(|root| root.text("METHOD"))
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        read.asks = method == "REQUEST";
        read.answers = matches!(
            method.as_str(),
            "REPLY" | "COUNTER" | "DECLINECOUNTER" | "REFRESH"
        );
        read.objects = Object::all(bytes).unwrap_or_default();
        read
    }

    /// The event `uid`, as a calendar keeps it. One with no UID can't be told from others.
    fn object(&self, uid: &str) -> Option<&Object> {
        self.objects
            .iter()
            .find(|o| !uid.is_empty() && o.uid() == uid)
    }
}

/// An event of an invitation, by where it is.
#[derive(Clone)]
struct Asked {
    /// Its message and attachment (`Mirador::invites`).
    file: (String, String),
    uid: String,
    account: String,
}

/// What can be done with an invitation's event.
#[derive(Debug, PartialEq)]
enum Stand {
    /// No calendar here takes it: the system opens the file.
    File,
    Nothing,
    Add {
        calendar: String,
    },
    There {
        key: Key,
        /// This copy is newer, and the calendar takes it.
        newer: bool,
    },
    Invited {
        /// Where it is, once it is in a calendar.
        key: Option<Key>,
        calendar: String,
        mine: Vec<String>,
        answer: Answer,
        newer: bool,
        /// The calendar's server sends the answer.
        told: bool,
    },
    CalledOff(Key),
}

/// The occurrence an invitation is for, when it is for one of a series alone.
fn apart(object: &Object) -> Option<&When> {
    object.events().next().and_then(|event| event.id.as_ref())
}

/// The subject of the email that answers an invitation.
fn subject(answer: Answer, title: &str) -> SharedString {
    let title = calendar::title_words(title);
    match answer {
        Answer::No => t!("calendar-reply-no", title = title),
        Answer::Maybe => t!("calendar-reply-maybe", title = title),
        Answer::Yes | Answer::None => t!("calendar-reply-yes", title = title),
    }
}

impl Mirador {
    /// Every address the user is invited by.
    pub(super) fn every_own_address(&self) -> Vec<String> {
        // The sample's.
        if self.settings.accounts.is_empty() {
            let shown = self.signature_accounts().into_iter();
            return shown.map(|(_, address)| address).collect();
        }
        let accounts = self.settings.accounts.iter();
        accounts
            .flat_map(|account| account.addresses())
            .map(str::to_string)
            .collect()
    }

    fn stand(&self, asked: &Asked, cx: &App) -> Stand {
        let Some(Some(invite)) = self.invites.get(&asked.file) else {
            return Stand::Nothing;
        };
        let shown = invite.events.iter().find(|e| e.uid == asked.uid);
        let called_off = shown.is_some_and(|e| e.cancelled);
        let desk = self.calendar.desk.read(cx);
        let book = desk.book();
        let takes = |calendar: &str| book.calendar(calendar).is_some_and(|c| c.writable);
        let (Some(object), true) = (
            invite.object(&asked.uid),
            book.calendars().iter().any(|c| c.writable),
        ) else {
            return if called_off {
                Stand::Nothing
            } else {
                Stand::File
            };
        };
        let Some(event) = object.events().next() else {
            return Stand::File;
        };
        let there = book.by_uid(&asked.uid);
        let kept = there.as_ref().and_then(|key| book.object(key));
        if called_off {
            let still = kept.is_some_and(|kept| match &event.id {
                Some(id) => kept.holds(id, &here()),
                // Not when it was called off before what the calendar has.
                None => !kept.newer_than(object, &here()),
            });
            return match there.filter(|key| still && takes(&key.calendar)) {
                Some(key) => Stand::CalledOff(key),
                None => Stand::Nothing,
            };
        }
        let changes = there.as_ref().is_some_and(|key| takes(&key.calendar));
        let newer = changes && kept.is_some_and(|kept| object.newer_than(kept, &here()));
        if invite.answers {
            return match there {
                Some(key) => Stand::There { key, newer: false },
                None => Stand::Nothing,
            };
        }
        let calendar = match &there {
            Some(key) => Some(key.calendar.clone()),
            None => desk.calendar_for_invited(event, calendar::prefs().calendar.as_deref()),
        };
        let mut mine = self.own_addresses(&asked.account);
        mine.extend(self.every_own_address());
        if let Some(calendar) = &calendar {
            mine.extend(desk.mine(calendar));
        }
        let own = kept
            .filter(|_| !newer)
            .and_then(|k| k.copy_of_event(event, &here()));
        let answer = own.unwrap_or(event).my_answer(&mine);
        match (there, calendar, answer) {
            (there, Some(calendar), Some(answer))
                if invite.asks && (changes || there.is_none()) =>
            {
                Stand::Invited {
                    told: desk.tells(&calendar, event),
                    key: there,
                    calendar,
                    mine,
                    answer,
                    newer,
                }
            }
            (Some(key), ..) => Stand::There { key, newer },
            (None, Some(calendar), _) => Stand::Add { calendar },
            (None, None, _) => Stand::File,
        }
    }

    /// The event of an invitation, as a calendar keeps it.
    fn invited_object(&self, asked: &Asked) -> Option<Object> {
        let invite = self.invites.get(&asked.file)?.as_ref()?;
        invite.object(&asked.uid).cloned()
    }

    /// The card's buttons for an event, and a line under them on where an answer goes.
    /// `i` is the card's number in the conversation.
    pub(super) fn invite_buttons(
        &self,
        t: &Theme,
        event: &invite::Event,
        att: &mail::Attachment,
        account: Option<&str>,
        i: usize,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, Option<AnyElement>) {
        let asked = Asked {
            file: (att.message_id.clone(), att.attachment_id.clone()),
            uid: event.uid.clone(),
            account: account.unwrap_or(&self.account_id).to_string(),
        };
        let stand = self.stand(&asked, cx);
        let act = |id: &'static str, label: SharedString, kind: ButtonKind, cx: &App| {
            button(t, kind, &label, None)
                .id((id, i))
                .reader_stop(self.key_stop((id, i), cx), 9., t.violet)
                .a11y_button(label)
                .press_soft()
        };
        let open = |key: Key, cx: &mut Context<Self>| {
            let id = self.invited_object(&asked);
            let at = id.and_then(|o| o.starts(&here()));
            act(
                "event-open",
                t!("calendar-invite-open"),
                ButtonKind::Secondary,
                cx,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.show_event(key.clone(), at, cx);
                // From a message's own window: the calendar is in the main one.
                if message_window_of(window).is_some() {
                    cx.defer(crate::show_main_window);
                }
            }))
            .into_any_element()
        };
        match stand {
            Stand::Nothing => (Vec::new(), None),
            Stand::File => {
                let (invitation, account) = (att.clone(), account.map(str::to_string));
                let add = act(
                    "event-add",
                    t!("reading-add-to-calendar"),
                    ButtonKind::Secondary,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.fetch_attachment(
                        invitation.clone(),
                        account.as_deref(),
                        Fetch::Open,
                        message_window_of(window),
                        cx,
                    )
                }));
                (vec![add.into_any_element()], None)
            }
            Stand::Add { calendar } => {
                let asked = asked.clone();
                let add = act(
                    "event-add",
                    t!("reading-add-to-calendar"),
                    ButtonKind::Secondary,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.add_invited(&asked, &calendar, message_window_of(window), cx)
                }));
                (vec![add.into_any_element()], None)
            }
            Stand::There { key, newer } => {
                let update = newer.then(|| {
                    let (asked, key) = (asked.clone(), key.clone());
                    act(
                        "event-update",
                        t!("calendar-invite-update"),
                        ButtonKind::Secondary,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let host = message_window_of(window);
                        let Some(object) = this.invited_object(&asked) else {
                            return;
                        };
                        let ics = object.write();
                        this.change_invited(&key, Change::Update { ics }, host, cx);
                    }))
                    .into_any_element()
                });
                let open = open(key, cx);
                (update.into_iter().chain([open]).collect(), None)
            }
            Stand::CalledOff(key) => {
                let one = self
                    .invited_object(&asked)
                    .and_then(|object| apart(&object).cloned());
                let remove = act(
                    "event-remove",
                    t!("calendar-invite-remove"),
                    ButtonKind::Secondary,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    let change = Change::Remove {
                        scope: if one.is_some() {
                            Scope::One
                        } else {
                            Scope::All
                        },
                        id: one.clone(),
                    };
                    this.change_invited(&key, change, message_window_of(window), cx);
                }));
                (vec![remove.into_any_element()], None)
            }
            Stand::Invited {
                key,
                answer: now,
                told,
                ..
            } => {
                let choices = [
                    ("event-accept", Answer::Yes, t!("calendar-accept")),
                    ("event-maybe", Answer::Maybe, t!("calendar-maybe")),
                    ("event-decline", Answer::No, t!("calendar-decline")),
                ];
                let mut buttons: Vec<AnyElement> = choices
                    .into_iter()
                    .map(|(id, answer, label)| {
                        let asked = asked.clone();
                        let on = now == answer;
                        let kind = if on {
                            ButtonKind::Primary
                        } else {
                            ButtonKind::Secondary
                        };
                        act(id, label, kind, cx)
                            .role(gpui::Role::RadioButton)
                            .aria_selected(on)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.answer_invited(&asked, answer, message_window_of(window), cx)
                            }))
                            .into_any_element()
                    })
                    .collect();
                buttons.extend(key.map(|key| open(key, cx)));
                let who = self.invited_object(&asked).and_then(|object| {
                    let event = object.events().next()?;
                    Some(event.organizer.as_ref()?.shown().to_string())
                });
                let note = who.map(|who| {
                    div()
                        .child(meta(calendar::answer_note(&who, told), t.text3))
                        .into_any_element()
                });
                (buttons, note)
            }
        }
    }

    fn change_invited(
        &mut self,
        key: &Key,
        change: Change,
        host: Option<AnyWindowHandle>,
        cx: &mut Context<Self>,
    ) -> bool {
        let desk = self.calendar.desk.clone();
        let done = desk.update(cx, |desk, cx| desk.change(key, change, cx));
        if let Err(why) = &done {
            self.say_in(host, format!("{why:#}"));
        }
        cx.notify();
        done.is_ok()
    }

    fn put_invited(
        &mut self,
        calendar: &str,
        object: &Object,
        host: Option<AnyWindowHandle>,
        cx: &mut Context<Self>,
    ) -> bool {
        let desk = self.calendar.desk.clone();
        let done = desk.update(cx, |desk, cx| desk.add_object(calendar, object, cx));
        match &done {
            Ok(_) => {
                let desk = desk.read(cx);
                let name = desk.book().calendar(calendar).map(|c| c.name.clone());
                let name = name.unwrap_or_default();
                self.say_in(host, t!("calendar-invite-added", calendar = name));
            }
            Err(why) => self.say_in(host, format!("{why:#}")),
        }
        cx.notify();
        done.is_ok()
    }

    fn add_invited(
        &mut self,
        asked: &Asked,
        calendar: &str,
        host: Option<AnyWindowHandle>,
        cx: &mut Context<Self>,
    ) {
        if let Some(object) = self.invited_object(asked) {
            self.put_invited(calendar, &object, host, cx);
        }
    }

    /// Accept, Maybe or Decline: in the calendar, and to who sends the invitation.
    fn answer_invited(
        &mut self,
        asked: &Asked,
        answer: Answer,
        host: Option<AnyWindowHandle>,
        cx: &mut Context<Self>,
    ) {
        let (
            Some(object),
            Stand::Invited {
                key,
                calendar,
                mine,
                newer,
                told,
                ..
            },
        ) = (self.invited_object(asked), self.stand(asked, cx))
        else {
            return;
        };
        // An invitation declined that is in no calendar is not put in one for that.
        let told = told && (key.is_some() || answer != Answer::No);
        let reply = if told {
            None
        } else {
            match self.reply_to(&object, None, &mine, answer, Some(&asked.account)) {
                Some(reply) if self.is_writing(host, cx) => {
                    self.say_in(host, t!("calendar-answer-busy", who = reply.who));
                    cx.notify();
                    return;
                }
                reply => reply,
            }
        };
        let id = apart(&object).cloned();
        let change = Change::Answer { id, mine, answer };
        let done = match key {
            Some(key) => {
                let ics = object.write();
                (!newer || self.change_invited(&key, Change::Update { ics }, host, cx))
                    && self.change_invited(&key, change, host, cx)
            }
            None if answer == Answer::No => true,
            None => {
                let mut object = object;
                match object.apply(&change, Timestamp::now(), &here()) {
                    Ok(_) => self.put_invited(&calendar, &object, host, cx),
                    Err(why) => {
                        self.say_in(host, format!("{why:#}"));
                        false
                    }
                }
            }
        };
        if done && let Some(reply) = reply {
            self.write_reply(reply, host, cx);
        }
        cx.notify();
    }

    /// An event of the calendar was answered there: the email to who sends its invitations,
    /// where the calendar's server does not.
    pub(super) fn answered_in_calendar(
        &mut self,
        key: &Key,
        id: Option<&When>,
        answer: Answer,
        cx: &mut Context<Self>,
    ) {
        let desk = self.calendar.desk.read(cx);
        let Some(object) = desk.book().object(key).cloned() else {
            return;
        };
        let mine = desk.mine(&key.calendar);
        let told = object
            .events()
            .next()
            .is_none_or(|event| desk.tells(&key.calendar, event));
        if told {
            return;
        }
        let Some(reply) = self.reply_to(&object, id, &mine, answer, None) else {
            return;
        };
        if self.is_writing(None, cx) {
            self.say_in(None, t!("calendar-answer-busy", who = reply.who));
            cx.notify();
        } else {
            self.write_reply(reply, None, cx);
        }
    }

    /// Whether a message is being written in the window `host`: another is not started.
    fn is_writing(&mut self, host: Option<AnyWindowHandle>, cx: &mut Context<Self>) -> bool {
        self.on_desk(host, cx, |this, _| this.compose.is_some() || this.palette)
    }

    /// The email that answers `object`, or the occurrence `id` of it. From `account` when
    /// that is the one invited, else from the account that is.
    fn reply_to(
        &self,
        object: &Object,
        id: Option<&When>,
        mine: &[String],
        answer: Answer,
        account: Option<&str>,
    ) -> Option<Reply> {
        let event = object.events().next()?;
        let to = event.organizer.clone()?;
        let file = object.reply(id, mine, answer, Timestamp::now(), &here())?;
        let invited = invited_by(event, mine)?;
        let owns = |id: &str| {
            let own = self.own_addresses(id);
            own.iter().any(|a| a.eq_ignore_ascii_case(&invited))
        };
        let account = account
            .filter(|id| owns(id))
            .map(str::to_string)
            .or_else(|| {
                let mut accounts = self.settings.accounts.iter();
                accounts.find(|a| a.owns(&invited)).map(|a| a.id.clone())
            });
        Some(Reply {
            who: to.shown().to_string(),
            to,
            subject: subject(answer, &event.title).to_string(),
            file,
            account,
            invited,
        })
    }

    /// Opens a reply as a new message, for the user to add to and send.
    fn write_reply(&mut self, reply: Reply, host: Option<AnyWindowHandle>, cx: &mut Context<Self>) {
        let link = super::calendar_window::message_to(&[reply.to.email], &reply.subject);
        self.on_desk(host, cx, |this, cx| {
            this.open_mailto_here(&link, reply.account.clone(), host, cx);
            // Whoever reads the answer knows the user by the address they invited.
            let from = reply
                .account
                .as_deref()
                .map(|account| this.alias_from(account, &reply.invited));
            let Some(composer) = &mut this.compose else {
                return;
            };
            if let Some(from) = from {
                composer.from = from;
            }
            composer.files.push(mail::OutgoingFile {
                name: "invite.ics".into(),
                mime: "text/calendar".into(),
                bytes: reply.file.into_bytes(),
            });
            this.composer_changed(cx);
        });
        cx.notify();
    }
}

/// An answer by email.
struct Reply {
    to: Person,
    who: String,
    subject: String,
    /// The calendar file that says it to their calendar.
    file: String,
    account: Option<String>,
    /// The user's address that was invited.
    invited: String,
}

/// Which of `mine` an event's guests have.
fn invited_by(event: &Event, mine: &[String]) -> Option<String> {
    mine.iter()
        .find(|m| event.guests.iter().any(|g| g.person.is(m)))
        .cloned()
}
