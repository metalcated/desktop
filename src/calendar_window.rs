//! The calendar in the main window: shown in place of the list and the reading pane, from
//! its row in the sidebar, and what joins it to the mail: reminders as notifications, the
//! mail accounts whose sign-in opens calendars too, and messages to an event's guests.
//!
//! The calendars of a Microsoft account come with its mail: its sign-in asks for both, and
//! they are added as the account is (`calendars_with_mail`). So do those of a Google account
//! added with an app password, which opens both.

use std::collections::{HashSet, VecDeque};

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, SharedString, Subscription, Task, Window, div};
use mirador_calendar::book::{Key, Seen};
use mirador_calendar::dav::Failure;
use mirador_calendar::jiff::Timestamp;
use mirador_core::accounts::Kind as AccountKind;
use mirador_core::settings::AccountRef;

use super::{Mirador, Pane};
use crate::calendar::{self, Desk, DeskEvent, Found, Login, PaneEvent, Provider};
use crate::ui::dp;

/// The reminders shown whose click still finds its event. Older ones open the calendar.
const REMINDERS_KEPT: usize = 60;

/// What the calendar does as soon as it is drawn.
pub(super) enum Wanted {
    Event(Key, Option<Timestamp>),
    /// `MIRADOR_SCREEN=calendar-…`, on the sample data (screenshots).
    Screen(String),
}

pub(super) struct Calendar {
    pub desk: Entity<Desk>,
    pub pane: Option<Entity<calendar::Pane>>,
    pub shown: bool,
    wanted: Option<Wanted>,
    /// By the number in a reminder's notification (`remind`).
    reminders: VecDeque<(i64, Key, Timestamp)>,
    /// The accounts of the mail, by id, whose calendars are being looked for.
    looking: HashSet<String>,
    /// Those whose sign-in was not given for their calendars: the calendar offers Microsoft's
    /// page for them (`Login::offered`).
    unasked: HashSet<String>,
    /// Those that came back from signing in again, for both, without it: next time only the
    /// mail is asked for, as their organization may not allow the calendars.
    mail_alone: HashSet<String>,
    _reminds: Subscription,
    _writes: Option<Subscription>,
}

impl Calendar {
    /// `screen` is `MIRADOR_SCREEN`: "calendar" and what follows it open the sample's.
    pub fn new(sample: bool, screen: &str, cx: &mut Context<Mirador>) -> Self {
        let desk = Desk::start(sample, cx);
        let _reminds = cx.subscribe(&desk, |this, _, event, cx| match event {
            DeskEvent::Remind(due) => this.remind(due),
            DeskEvent::Asking => this.calendars_with_mail(None, cx),
        });
        let screen = screen.strip_prefix("calendar").filter(|_| sample);
        let screen = screen.map(|rest| rest.trim_start_matches('-').to_string());
        Calendar {
            desk,
            pane: None,
            shown: screen.is_some(),
            wanted: screen.map(Wanted::Screen),
            reminders: VecDeque::new(),
            looking: HashSet::new(),
            unasked: HashSet::new(),
            mail_alone: HashSet::new(),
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

/// Whether `account` is a Google one whose mail signs in with an app password.
fn by_app_password(account: &AccountRef) -> bool {
    account.kind() == AccountKind::Imap
        && account.oauth.is_none()
        && account.servers.as_ref().is_some_and(|s| s.is_gmail())
}

/// The mail accounts whose provider may have calendars for them: with the same password, for
/// those that sign in with one to servers of their own, or with a sign-in of the calendar's
/// own on Google's or Microsoft's page. A JMAP token is for JMAP. `offered` are the accounts
/// whose calendars the calendar offers by itself.
fn logins(settings: &mirador_core::settings::Settings, offered: &HashSet<String>) -> Vec<Login> {
    let of = |account: &AccountRef| login(account, offered.contains(&account.id));
    settings.accounts.iter().filter_map(of).collect()
}

fn login(account: &AccountRef, offered: bool) -> Option<Login> {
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
        offered,
    })
}

/// Whether the calendars of `account`, a Microsoft or a Google one, are here already.
fn here(desk: &Desk, account: &AccountRef) -> bool {
    let of_google = |user: &str| desk.book().google(user).is_some();
    match &account.servers {
        Some(servers) if by_app_password(account) => {
            of_google(&servers.username) || of_google(&account.email)
        }
        _ => {
            let email = std::slice::from_ref(&account.email);
            desk.book().microsoft(email).is_some()
        }
    }
}

impl Mirador {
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
        let logins = logins(&self.settings, &self.offered_calendars(cx));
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

    /// Adds the calendars of the Microsoft accounts whose mail is here, each once, with the
    /// sign-in of their mail. An account whose sign-in was not given for them is offered
    /// Microsoft's page in the calendar instead. A Google account with an app password gets
    /// them as it is added; one from before is offered them. `signed_in` is the account that
    /// just did, whose user is told of its calendars.
    pub(super) fn calendars_with_mail(&mut self, signed_in: Option<&str>, cx: &mut Context<Self>) {
        if let Some(account) = signed_in {
            self.calendar.unasked.remove(account);
            self.calendar.mail_alone.remove(account);
            let desk = self.calendar.desk.clone();
            desk.update(cx, |desk, cx| desk.mail_signed_in(account, cx));
        }
        let desk = self.calendar.desk.read(cx);
        if !desk.ready() {
            return;
        }
        let registered = desk.provider(Provider::Microsoft);
        let came = calendar::prefs().with_mail;
        let (mut there, mut wanted) = (Vec::new(), Vec::new());
        for account in &self.settings.accounts {
            let id = &account.id;
            let google = by_app_password(account);
            if !(google || registered && account.kind() == AccountKind::Microsoft)
                || came.contains(id)
                || self.calendar.looking.contains(id)
                || self.calendar.unasked.contains(id)
            {
                continue;
            }
            if here(desk, account) {
                there.push(id.clone());
            } else if !google || signed_in == Some(id.as_str()) {
                wanted.push((google, account.clone()));
            }
        }
        // Added by hand before: they are not to come again once they are removed.
        for id in there {
            calendar::came_with_mail(&id);
        }
        for (google, account) in wanted {
            let told = signed_in == Some(account.id.as_str());
            let desk = self.calendar.desk.read(cx);
            if !google {
                let looking = desk.look_with_mail(&account.id, cx);
                self.add_with_mail(&account, told, looking, Desk::add_arrived, cx);
            } else if let Some(login) = login(&account, false) {
                let looking = desk.find(login.look(), cx);
                let add = |desk: &mut Desk, found: Found, cx: &mut Context<Desk>| {
                    desk.add_account(&found, None, cx);
                };
                self.add_with_mail(&account, told, looking, add, cx);
            }
        }
    }

    /// Adds what `looking` finds for the mail account `account`, whose user is `told` so.
    fn add_with_mail<T: 'static>(
        &mut self,
        account: &AccountRef,
        told: bool,
        looking: Task<Result<T, Failure>>,
        add: impl FnOnce(&mut Desk, T, &mut Context<Desk>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let (id, email) = (account.id.clone(), account.email.clone());
        self.calendar.looking.insert(id.clone());
        cx.spawn(async move |this, cx| {
            let found = looking.await;
            this.update(cx, |this, cx| {
                this.calendar.looking.remove(&id);
                // Signed out meanwhile.
                if this.account_ref(&id).is_none() {
                    return;
                }
                match found {
                    Ok(found) => {
                        calendar::came_with_mail(&id);
                        let desk = this.calendar.desk.clone();
                        desk.update(cx, |desk, cx| add(desk, found, cx));
                        if told {
                            this.tell(t!("calendar-came-with-mail", email = email));
                        }
                    }
                    // Looked for again the next time the calendars are.
                    Err(why) if why.passes() => {}
                    Err(_) => {
                        this.calendar.unasked.insert(id);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The accounts whose calendars are offered: not those the user said no to, nor those
    /// that are here by now.
    fn offered_calendars(&self, cx: &App) -> HashSet<String> {
        let desk = self.calendar.desk.read(cx);
        let came = calendar::prefs().with_mail;
        let lacks = |account: &&AccountRef| {
            let id = &account.id;
            let from_before = || desk.ready() && by_app_password(account);
            (self.calendar.unasked.contains(id) || from_before())
                && !came.contains(id)
                && !self.calendar.looking.contains(id)
                && !here(desk, account)
        };
        let accounts = self.settings.accounts.iter().filter(lacks);
        accounts.map(|account| account.id.clone()).collect()
    }

    /// Whether `account`, signing in to Microsoft again, is asked for its calendars too: when
    /// those here use its sign-in, unless it came back without it the last time.
    pub(super) fn asks_for_calendars(&self, account: &str, cx: &App) -> bool {
        !self.calendar.mail_alone.contains(account)
            && self.calendar.desk.read(cx).needs_mail(account)
    }

    /// `account` was asked for its mail and its calendars, and did not come back signed in.
    pub(super) fn not_with_calendars(&mut self, account: &str) {
        self.calendar.mail_alone.insert(account.to_string());
    }

    /// `account` was signed out: the calendars that used its sign-in go with its mail.
    pub(super) fn calendars_without_mail(&mut self, account: &str, cx: &mut Context<Self>) {
        self.calendar.unasked.remove(account);
        self.calendar.mail_alone.remove(account);
        calendar::edit_prefs(|prefs| prefs.with_mail.retain(|a| a != account));
        let desk = self.calendar.desk.clone();
        desk.update(cx, |desk, cx| desk.mail_gone(account, cx));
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

/// A new message to these addresses, as a link (`Mirador::open_mailto`).
pub(super) fn message_to(to: &[String], subject: &str) -> String {
    let mut link = mirador_calendar::Url::parse("mailto:").expect("a mailto link");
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
