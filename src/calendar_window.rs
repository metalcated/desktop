//! The calendar in the main window: shown in place of the list and the reading pane, from
//! its row in the sidebar, and what joins it to the mail: reminders as notifications, the
//! mail accounts whose sign-in opens calendars too, and messages to an event's guests.

use std::collections::VecDeque;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, SharedString, Subscription, Window, div};
use nimbra_calendar::book::{Key, Seen};
use nimbra_calendar::jiff::Timestamp;
use nimbra_core::accounts::Kind as AccountKind;
use nimbra_core::settings::AccountRef;

use super::{Nimbra, Pane};
use crate::calendar::{self, Desk, DeskEvent, Login, PaneEvent, Provider};
use crate::ui::dp;

/// The reminders shown whose click still finds its event. Older ones open the calendar.
const REMINDERS_KEPT: usize = 60;

/// What the calendar does as soon as it is drawn.
pub(super) enum Wanted {
    Event(Key, Option<Timestamp>),
    /// `NIMBRA_SCREEN=calendar-…`, on the sample data (screenshots).
    Screen(String),
}

pub(super) struct Calendar {
    pub desk: Entity<Desk>,
    pub pane: Option<Entity<calendar::Pane>>,
    pub shown: bool,
    wanted: Option<Wanted>,
    /// By the number in a reminder's notification (`remind`).
    reminders: VecDeque<(i64, Key, Timestamp)>,
    _reminds: Subscription,
    _writes: Option<Subscription>,
}

impl Calendar {
    /// `screen` is `NIMBRA_SCREEN`: "calendar" and what follows it open the sample's.
    pub fn new(sample: bool, screen: &str, cx: &mut Context<Nimbra>) -> Self {
        let desk = Desk::start(sample, cx);
        let _reminds = cx.subscribe(&desk, |this, _, event, _| match event {
            DeskEvent::Remind(due) => this.remind(due),
        });
        let screen = screen.strip_prefix("calendar").filter(|_| sample);
        let screen = screen.map(|rest| rest.trim_start_matches('-').to_string());
        Calendar {
            desk,
            pane: None,
            shown: screen.is_some(),
            wanted: screen.map(Wanted::Screen),
            reminders: VecDeque::new(),
            _reminds,
            _writes: None,
        }
    }
}

#[cfg(test)]
impl Calendar {
    /// The numbers of the reminders shown.
    pub fn reminders(&self) -> Vec<i64> {
        self.reminders.iter().map(|(n, ..)| *n).collect()
    }
}

/// The mail accounts whose provider may have calendars for them: with the same password, for
/// those that sign in with one to servers of their own, or with a sign-in of the calendar's
/// own on Google's or Microsoft's page, as the mail's is for the mail alone. A JMAP token is
/// for JMAP.
fn logins(settings: &nimbra_core::settings::Settings) -> Vec<Login> {
    let of = |account: &AccountRef| {
        let on = match account.kind() {
            AccountKind::Gmail => Some(Provider::Google),
            AccountKind::Microsoft => Some(Provider::Microsoft),
            AccountKind::Imap if account.oauth.is_none() => None,
            AccountKind::Imap | AccountKind::Jmap => return None,
        };
        let (mut user, mut hosts) = (account.email.clone(), Vec::new());
        if on.is_none() {
            let servers = account.servers.as_ref()?;
            user.clone_from(&servers.username);
            hosts = vec![servers.imap.host.clone(), servers.smtp.host.clone()];
            hosts.dedup();
        }
        Some(Login {
            account: account.id.clone(),
            email: account.email.clone(),
            user,
            hosts,
            on,
        })
    };
    settings.accounts.iter().filter_map(of).collect()
}

impl Nimbra {
    /// Shows the calendar where the list and the reading pane are.
    pub(super) fn show_calendar(&mut self, cx: &mut Context<Self>) {
        if self.window_covered() {
            return;
        }
        self.leave_sidebar(cx);
        self.menu = None;
        self.calendar.shown = true;
        cx.notify();
    }

    fn show_in_calendar(&mut self, wanted: Wanted, cx: &mut Context<Self>) {
        self.calendar.wanted = Some(wanted);
        self.leave_sidebar(cx);
        self.menu = None;
        self.calendar.shown = true;
        cx.notify();
    }

    /// An event of the calendar, opened on its day.
    pub(super) fn show_event(&mut self, key: Key, at: Option<Timestamp>, cx: &mut Context<Self>) {
        self.show_in_calendar(Wanted::Event(key, at), cx);
    }

    /// Back to the mail, as it was left.
    pub(super) fn leave_calendar(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.calendar.shown) {
            self.pending_focus = Some(self.focus.clone());
            cx.notify();
        }
    }

    /// The calendar's screen, made the first time it is shown. Before each frame: it is told
    /// how large it is, gets the keyboard when nothing else of the window has it, and does
    /// what it was opened for.
    pub(super) fn follow_calendar(
        &mut self,
        size: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A reply is written under its conversation, which the calendar would hide.
        if self.calendar.shown && self.compose.is_some() && self.compose_docked() {
            self.leave_calendar(cx);
        }
        if !self.calendar.shown {
            return;
        }
        let pane = match &self.calendar.pane {
            Some(pane) => pane.clone(),
            None => {
                let desk = self.calendar.desk.clone();
                let pane = cx.new(|cx| calendar::Pane::new(desk, window, cx));
                self.calendar._writes = Some(cx.subscribe(&pane, |this, _, event, cx| {
                    this.calendar_asked(event, cx);
                }));
                // Its sheets and menus are drawn by the window, over everything in it.
                cx.observe(&pane, |_, _, cx| cx.notify()).detach();
                self.calendar.pane = Some(pane.clone());
                pane
            }
        };
        let logins = logins(&self.settings);
        let own = self.every_own_address();
        self.calendar.desk.update(cx, |desk, _| desk.set_own(own));
        pane.update(cx, |pane, _| pane.frame(self.dark, size, logins));
        let free = !self.modal_open()
            && !self.palette
            && !self.finder_open
            && self.compose.is_none()
            && self.pane == Pane::List;
        let wanted = self.calendar.wanted.take();
        if wanted.is_none() && !(free && self.focus.is_focused(window)) {
            return;
        }
        cx.defer_in(window, move |_, window, cx| {
            pane.update(cx, |pane, cx| match wanted {
                Some(Wanted::Event(key, at)) => pane.open_at(&key, at, window, cx),
                Some(Wanted::Screen(name)) => pane.screen(&name, window, cx),
                None => pane.take_focus(window, cx),
            })
        });
    }

    /// The calendar, in the room beside the sidebar.
    pub(super) fn calendar_view(&self) -> Option<AnyElement> {
        let pane = self.calendar.pane.clone().filter(|_| self.calendar.shown)?;
        Some(
            div()
                .flex_1()
                .min_w(dp(0.))
                .h_full()
                .child(pane)
                .into_any_element(),
        )
    }

    /// Its sheets and menus, over the whole window.
    pub(super) fn calendar_overlay(&self, window: &Window, cx: &mut App) -> Option<AnyElement> {
        let pane = self.calendar.pane.clone().filter(|_| self.calendar.shown)?;
        pane.update(cx, |pane, cx| pane.overlay(window, cx))
    }

    /// Esc over the calendar: whether it had something to close.
    pub(super) fn dismiss_in_calendar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(pane) = self.calendar.pane.clone().filter(|_| self.calendar.shown) else {
            return false;
        };
        pane.update(cx, |pane, cx| pane.dismiss(window, cx))
    }

    /// The Mac woke, or the network is back.
    pub(super) fn sync_calendars(&mut self, cx: &mut Context<Self>) {
        self.calendar.desk.update(cx, |desk, cx| desk.sync_all(cx));
    }

    fn calendar_asked(&mut self, event: &PaneEvent, cx: &mut Context<Self>) {
        match event {
            PaneEvent::Leave => self.leave_calendar(cx),
            PaneEvent::Write { to, subject } => {
                self.open_mailto(&message_to(to, subject), None, None, cx);
            }
            PaneEvent::Answered { key, id, answer } => {
                self.answered_in_calendar(key, id.as_ref(), *answer, cx)
            }
        }
    }

    // --------------------------------------------------------------------- reminders

    /// Shows a notification for each event about to start.
    fn remind(&mut self, due: &[Seen]) {
        if !self.settings.notifications || !calendar::prefs().reminders {
            return;
        }
        for seen in due {
            // Another for each time it takes place, and none that a run before used.
            let last = self.calendar.reminders.back().map_or(0, |(n, ..)| *n);
            let number = Timestamp::now().as_millisecond().max(last + 1);
            self.calendar
                .reminders
                .push_back((number, seen.key.clone(), seen.at.start));
            while self.calendar.reminders.len() > REMINDERS_KEPT {
                self.calendar.reminders.pop_front();
            }
            let (title, body) = reminder(seen);
            crate::notify::show(
                &format!("acct:{}:{number}", calendar::NOTICES),
                &title,
                &body,
                self.settings.notify_sound,
            );
        }
    }

    /// A click on a reminder.
    pub(super) fn open_reminder(&mut self, number: &str, cx: &mut Context<Self>) {
        let number: Option<i64> = number.parse().ok();
        let found = self
            .calendar
            .reminders
            .iter()
            .find(|(n, ..)| Some(*n) == number)
            .map(|(_, key, at)| (key.clone(), *at));
        match found {
            Some((key, at)) => self.show_event(key, Some(at), cx),
            None => self.show_calendar(cx),
        }
    }
}

/// A new message to these addresses, as a link (`Nimbra::open_mailto`).
pub(super) fn message_to(to: &[String], subject: &str) -> String {
    let mut link = nimbra_calendar::Url::parse("mailto:").expect("a mailto link");
    link.set_path(&to.join(","));
    // As `mailto::parse` reads it back: "+" is itself there, so a space is %20.
    let subject: String = subject
        .bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect();
    link.set_query(Some(&format!("subject={subject}")));
    link.into()
}

/// What a reminder says: the event, then when and where it is.
fn reminder(seen: &Seen) -> (SharedString, String) {
    let when = calendar::span_words(&seen.at, &calendar::here());
    let place = seen.at.event.place.trim();
    let body = if place.is_empty() {
        when
    } else {
        format!("{when}\n{place}")
    };
    (calendar::title_words(&seen.at.event.title), body)
}
