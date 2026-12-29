//! The calendar as it is used in the window, against a CalDAV server and a mail server that
//! answer from memory, through what a screen reader is told is there.

use std::io::{Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{Entity, VisualTestContext};
use mirador_calendar::dav::Transport;
use mirador_calendar::fake::{self, WORK};
use mirador_calendar::fake_graph::{self, FakeGraph};
use mirador_calendar::jiff::{SignedDuration, Timestamp, Zoned};
use mirador_core::testing::Fake as Mail;

use super::Mirador;
use super::a11y_tests::{A11yNode, A11yTree, press, redraw, screen_reader_on};
use super::app_tests::{OneApp, as_microsoft, launched_with, server_with, wait};
use super::calendar_invites::Invite;
use crate::calendar::tests::{Passwords, Provided};
use crate::calendar::{self, Desk};
use crate::mail;

/// The calendar shown on an account with one email, with the calendars of nobody yet.
struct Open<'a> {
    _one: OneApp,
    mirador: Entity<Mirador>,
    cx: &'a mut VisualTestContext,
    mail: Arc<Mail>,
    server: Arc<fake::Fake>,
    passwords: Arc<Passwords>,
}

impl<'a> Open<'a> {
    fn new(app: &'a mut gpui::TestAppContext) -> Self {
        let mail = server_with("me@example.com", "t1");
        let (_one, _, mirador, cx) = launched_with(app, std::slice::from_ref(&mail));
        screen_reader_on(cx);
        let server = Arc::new(fake::Fake::new(Default::default()));
        let passwords = Arc::new(Passwords::default());
        mirador.update(cx, |n, cx| {
            let (server, passwords) = (server.clone(), passwords.clone());
            let desk = n.calendar.desk.clone();
            desk.update(cx, |desk, cx| desk.ask(server, passwords, cx));
        });
        Open {
            _one,
            mirador,
            cx,
            mail,
            server,
            passwords,
        }
    }

    /// The same, with the server's calendars already added.
    fn signed_in(app: &'a mut gpui::TestAppContext) -> Self {
        let mut open = Self::new(app);
        open.press("Button", "Calendar");
        open.press("Button", "Add a calendar");
        open.press("Button", "Another account");
        open.fill("ann", "secret");
        open.press("Button", "Add");
        open.sees("Button", "Synced at");
        open
    }

    fn tree(&mut self) -> A11yTree {
        redraw(self.cx);
        A11yTree::of(self.cx)
    }

    /// What has this role and name, or failing that one that starts so.
    fn find(&mut self, role: &str, label: &str) -> Option<A11yNode> {
        let tree = self.tree();
        let exact = tree.find(role, label);
        exact.or_else(|| {
            let mut all = tree.with_role(role).into_iter();
            all.find(|n| n.label().is_some_and(|l| l.starts_with(label)))
        })
    }

    fn has(&mut self, role: &str, label: &str) -> bool {
        self.find(role, label).is_some()
    }

    fn sees(&mut self, role: &str, label: &str) -> A11yNode {
        match self.find(role, label) {
            Some(node) => node,
            None => panic!("no {role} “{label}” in {}", self.tree().dump()),
        }
    }

    fn press(&mut self, role: &str, label: &str) {
        let node = self.sees(role, label);
        press(self.cx, &node);
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    /// A click near the window's corner, beside any sheet.
    fn click_outside(&mut self) {
        let at = gpui::point(gpui::px(12.), gpui::px(12.));
        self.cx.simulate_click(at, gpui::Modifiers::none());
        self.cx.run_until_parked();
    }

    /// Whether a sheet or a menu of the calendar's is open.
    fn over(&mut self) -> bool {
        self.mirador.read_with(self.cx, |n, cx| {
            let pane = n.calendar.pane.as_ref();
            pane.is_some_and(|pane| pane.read(cx).over())
        })
    }

    fn types(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    /// The account's sheet, from its first field.
    fn fill(&mut self, user: &str, password: &str) {
        self.types(user);
        self.keys("tab");
        self.types(password);
        self.keys("tab");
        self.types("cal.example.com");
    }

    /// What was changed is on its way to the server.
    fn synced(&mut self) {
        wait(self.cx, Duration::from_secs(3));
    }

    fn desk<R>(&mut self, f: impl FnOnce(&mut Desk, &mut gpui::Context<Desk>) -> R) -> R {
        let desk = self
            .mirador
            .read_with(self.cx, |n, _| n.calendar.desk.clone());
        desk.update(self.cx, f)
    }

    /// The one file on the server.
    fn file(&self) -> String {
        let paths = self.server.paths();
        let [path] = &paths[..] else {
            panic!("one event on the server, not {paths:?}");
        };
        self.server.read(path).unwrap()
    }

    fn notice(&mut self) -> String {
        let notice = self.mirador.read_with(self.cx, |n, _| n.notice.clone());
        notice.unwrap_or_default().to_string()
    }
}

fn now() -> Zoned {
    Timestamp::now().to_zoned(calendar::here())
}

/// A calendar file with one event, an hour long, `ahead` of now.
fn event(uid: &str, title: &str, ahead: SignedDuration, more: &str) -> String {
    let at = |t: Timestamp| t.strftime("%Y%m%dT%H%M%SZ").to_string();
    let start = Timestamp::now() + ahead;
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{title}\r\n\
DTSTART:{}\r\nDTEND:{}\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n",
        at(start),
        at(start + SignedDuration::from_hours(1)),
    )
}

#[test]
fn an_account_is_added_once_its_password_is_right() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.press("Button", "Calendar");
    assert!(open.mirador.read_with(open.cx, |n, _| n.calendar.shown));
    open.press("Button", "Add a calendar");
    open.press("Button", "Another account");
    // Nothing typed yet: it says what is missing, and asks nobody.
    open.press("Button", "Add");
    open.sees("Alert", "Enter the address and the password.");
    open.fill("ann", "wrong");
    open.press("Button", "Add");
    assert!(
        open.passwords.names().is_empty(),
        "a password that is wrong"
    );
    assert!(open.desk(|desk, _| desk.book().sources().is_empty()));
    // The same sheet, with what was typed: only the password again.
    open.sees("Alert", "The server did not take the password.");
    open.keys("shift-tab");
    open.keys("secondary-a");
    open.types("secret");
    open.press("Button", "Add");
    open.sees("Button", "Synced at");
    assert_eq!(open.passwords.names().len(), 1);
    let names: Vec<_> = open.desk(|desk, _| {
        let all = desk.book().calendars().iter();
        all.map(|c| (c.name.clone(), c.writable)).collect()
    });
    assert_eq!(
        names,
        [("Work & play".into(), true), ("shared".into(), false)]
    );
    // Esc has nothing left to close, and stays in the calendar.
    open.keys("escape");
    assert!(open.mirador.read_with(open.cx, |n, _| n.calendar.shown));
}

#[test]
fn a_click_outside_keeps_the_sheet_an_account_is_added_in() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.press("Button", "Calendar");
    // Every kind there is to add, and the keyboard stays in the field it was in.
    open.press("Button", "Add a calendar");
    open.click_outside();
    open.press("Button", "Another account");
    open.types("an");
    open.click_outside();
    open.types("n");
    open.keys("tab");
    open.types("secret");
    open.keys("tab");
    open.types("cal.example.com");
    open.click_outside();
    open.press("Button", "Add");
    open.sees("Button", "Synced at");
    assert!(!open.over());
    // One there is already, until Cancel.
    open.press("Button", "Options for ann");
    open.press("MenuItem", "Edit the account");
    open.click_outside();
    open.sees("Dialog", "Edit the account");
    open.press("Button", "Cancel");
    assert!(!open.over());
    // Or Esc.
    open.press("Button", "Add a calendar");
    open.click_outside();
    assert!(open.over());
    open.keys("escape");
    assert!(!open.over());
    // A question is still left by a click outside it.
    open.press("Button", "Options for ann");
    open.press("MenuItem", "Remove from Mirador");
    assert!(open.over());
    open.click_outside();
    assert!(!open.over());
    assert_eq!(open.desk(|desk, _| desk.book().sources().len()), 1);
}

#[test]
fn an_event_is_made_changed_taken_back_and_deleted_on_the_server() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    open.keys("c");
    open.types("Lunch with Bea");
    open.keys("secondary-enter");
    open.synced();
    let file = open.file();
    assert!(file.contains("SUMMARY:Lunch with Bea"), "{file}");
    assert!(
        file.contains("BEGIN:VALARM"),
        "a reminder of its own: {file}"
    );
    assert!(open.server.paths()[0].starts_with(WORK));

    // Its card, and the editor from there.
    open.keys("a");
    open.press("ListItem", "Lunch with Bea");
    open.press("Button", "Edit");
    open.keys("secondary-a");
    open.types("Lunch with Bea and Theo");
    open.keys("secondary-enter");
    open.synced();
    assert!(open.file().contains("SUMMARY:Lunch with Bea and Theo"));

    // Esc leaves the editor once it is sure, and the event as it was.
    open.press("ListItem", "Lunch with Bea and Theo");
    open.press("Button", "Edit");
    open.types("Nothing of this");
    open.keys("escape");
    open.press("Button", "Discard");
    open.synced();
    assert!(open.file().contains("SUMMARY:Lunch with Bea and Theo"));

    // Deleting asks. Cancel keeps it.
    open.keys("escape");
    open.keys("backspace");
    open.sees("AlertDialog", "Delete “Lunch with Bea and Theo”?");
    open.press("Button", "Cancel");
    open.synced();
    assert_eq!(open.server.paths().len(), 1);
    open.keys("backspace");
    open.press("Button", "Delete");
    open.synced();
    assert!(open.server.paths().is_empty());
    assert!(!open.has("ListItem", "Lunch with Bea"));
}

#[test]
fn one_of_a_series_is_deleted_alone_or_all_of_it() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    let path = format!("{WORK}daily.ics");
    let daily = event(
        "daily",
        "Standup",
        SignedDuration::from_hours(1),
        "RRULE:FREQ=DAILY;COUNT=5\r\n",
    );
    open.server.write(&path, &daily);
    open.keys("secondary-r a");
    open.press("ListItem", "Standup");
    open.press("Button", "Delete");
    open.press("Button", "Only this event");
    open.synced();
    let file = open.file();
    assert_eq!(file.matches("EXDATE").count(), 1, "{file}");
    open.press("ListItem", "Standup");
    open.press("Button", "Delete");
    open.press("Button", "All events");
    open.synced();
    assert!(open.server.paths().is_empty());
}

#[test]
fn a_change_made_offline_waits_and_one_refused_is_taken_back() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    open.server.state.lock().unwrap().offline = true;
    open.keys("c");
    open.types("On the train");
    open.keys("secondary-enter a");
    open.synced();
    open.sees("ListItem", "On the train");
    assert!(open.server.paths().is_empty());
    open.server.state.lock().unwrap().offline = false;
    open.keys("secondary-r");
    assert!(open.file().contains("SUMMARY:On the train"));

    // A calendar that takes no more: the event goes, and it is said why.
    open.server.state.lock().unwrap().refuse = Some(403);
    open.keys("c");
    open.types("Not allowed");
    open.keys("secondary-enter");
    open.synced();
    assert!(!open.has("ListItem", "Not allowed"));
    open.press("Button", "OK");
    assert!(!open.has("Button", "OK"));
    assert_eq!(open.server.paths().len(), 1);
}

#[test]
fn the_keys_of_the_calendar_do_nothing_to_the_mail_behind_it() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    // Done, delete, star, reply, unread, spam and undo of the list.
    for key in [
        "e",
        "#",
        "s",
        "r",
        "u",
        "!",
        "x",
        "j",
        "k",
        "backspace",
        "z",
    ] {
        open.keys(key);
    }
    wait(open.cx, Duration::from_secs(30));
    assert_eq!(open.mail.asked(), Vec::new());
    assert!(open.mirador.read_with(open.cx, |n, _| n.compose.is_none()));
    // Back to the mail, whose keys work again.
    open.keys("g i");
    assert!(!open.mirador.read_with(open.cx, |n, _| n.calendar.shown));
    // The first opens the email, and the second files it.
    open.keys("e");
    open.keys("e");
    wait(open.cx, Duration::from_secs(30));
    assert_eq!(open.mail.asked().len(), 1);
}

#[test]
fn a_calendar_only_on_this_device_asks_no_server() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.keys("g c");
    open.press("Button", "Add a calendar");
    open.press("Button", "On this device");
    open.types("Family");
    open.keys("enter");
    open.keys("c");
    open.types("Dinner");
    open.keys("secondary-enter a");
    open.synced();
    open.sees("ListItem", "Dinner");
    assert_eq!(open.server.asked(), Vec::<String>::new());
    assert!(open.passwords.names().is_empty());
}

#[test]
fn a_reminder_opens_its_event() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    let alarm = "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\n";
    let soon = event("soon", "Dentist", SignedDuration::from_mins(20), alarm);
    open.server.write(&format!("{WORK}soon.ics"), &soon);
    open.keys("secondary-r");
    open.keys("g i");
    let reminders = |open: &mut Open| {
        let read = |n: &Mirador, _: &_| n.calendar.reminders();
        open.mirador.read_with(open.cx, read)
    };
    let at = |mins| Timestamp::now() + SignedDuration::from_mins(mins);
    open.desk(|desk, cx| desk.look(at(5), cx));
    open.cx.run_until_parked();
    assert_eq!(reminders(&mut open).len(), 0);
    open.desk(|desk, cx| desk.look(at(11), cx));
    open.desk(|desk, cx| desk.look(at(12), cx));
    open.cx.run_until_parked();
    let shown = reminders(&mut open);
    assert_eq!(shown.len(), 1, "once");
    let mirador = open.mirador.clone();
    mirador.update(open.cx, |n, cx| n.open_reminder(&shown[0].to_string(), cx));
    open.cx.run_until_parked();
    open.sees("Dialog", "Dentist");
}

#[test]
fn the_week_and_the_month_are_reached_by_their_keys() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    let path = format!("{WORK}now.ics");
    let now_on = event("now", "Workshop", SignedDuration::ZERO, "");
    open.server.write(&path, &now_on);
    open.keys("secondary-r");
    for key in ["d", "2", "3", "w", "m"] {
        open.keys(key);
        open.sees("Grid", "");
        // The work week has no weekend.
        let weekend = now().weekday().to_monday_zero_offset() > 4;
        if !(key == "3" && weekend) {
            open.sees("Button", "Workshop");
        }
        // The next days, weeks or months have it no more, and Today comes back to it.
        open.keys("n n n");
        assert!(!open.has("Button", "Workshop"), "after {key}");
        open.keys("t");
    }
}

#[test]
fn an_event_dragged_moves_by_quarters_and_z_puts_it_back() {
    use gpui::{Modifiers, MouseButton, point, px};
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    // At noon today, whatever the hour is now: its place is in the day either way.
    let noon = now().date().at(12, 0, 0, 0);
    let file = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:drag\r\nSUMMARY:Lunch\r\n\
DTSTART:{}\r\nDTEND:{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        noon.strftime("%Y%m%dT%H%M%S"),
        noon.date().at(13, 0, 0, 0).strftime("%Y%m%dT%H%M%S"),
    );
    open.server.write(&format!("{WORK}drag.ics"), &file);
    open.keys("secondary-r d");
    let starts = |open: &Open| {
        let file = open.file();
        let line = file.lines().find(|l| l.starts_with("DTSTART")).unwrap();
        line.rsplit('T').next().unwrap().to_string()
    };
    let node = open.sees("Button", "Lunch");
    let scale = open.cx.update(|window, _| window.scale_factor());
    let [x0, y0, x1, y1] = node.bounds().unwrap().map(|at| at as f32 / scale);
    // An hour is as tall as the event.
    let (at, hour) = (point(px((x0 + x1) / 2.), px((y0 + y1) / 2.)), y1 - y0);
    let none = Modifiers::none();
    // A press that hardly moves is no drag: it opens the event.
    open.cx.simulate_mouse_down(at, MouseButton::Left, none);
    open.cx.simulate_mouse_up(at, MouseButton::Left, none);
    open.sees("Dialog", "Lunch");
    open.keys("escape");
    open.cx.simulate_mouse_down(at, MouseButton::Left, none);
    for part in [0.4, 1., 1.52] {
        let to = at + point(px(0.), px(hour * part));
        open.cx.simulate_mouse_move(to, MouseButton::Left, none);
        open.cx.run_until_parked();
    }
    let to = at + point(px(0.), px(hour * 1.52));
    open.cx.simulate_mouse_up(to, MouseButton::Left, none);
    open.sees("Status", "Event moved");
    open.synced();
    assert_eq!(starts(&open), "133000");
    open.keys("z");
    open.synced();
    assert_eq!(starts(&open), "120000");
}

/// An invitation from Ann's colleague to the mail account, or to who else `to` is.
fn invitation(method: &str, number: u32, to: &str, more: &str) -> Vec<u8> {
    let more = format!(
        "SEQUENCE:{number}\r\nORGANIZER;CN=Cleo:mailto:cleo@example.com\r\n\
ATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:{to}\r\n{more}"
    );
    event("plan", "Planning", SignedDuration::from_hours(3), &more)
        .replace(
            "VERSION:2.0\r\n",
            &format!("VERSION:2.0\r\nMETHOD:{method}\r\n"),
        )
        .into_bytes()
}

impl Open<'_> {
    /// Opens the email, with this file on it.
    fn receives(&mut self, file: &[u8]) {
        let mirador = self.mirador.clone();
        mirador.update(self.cx, |n, cx| {
            n.leave_calendar(cx);
            n.open(0);
            n.open_selected(cx);
        });
        self.cx.run_until_parked();
        mirador.update(self.cx, |n, cx| {
            let att = mail::Attachment {
                message_id: "m1".into(),
                attachment_id: "a1".into(),
                name: "invite.ics".into(),
                mime: "text/calendar".into(),
                size: file.len() as u64,
                rfc_message_id: None,
            };
            let key = (att.message_id.clone(), att.attachment_id.clone());
            n.invites.insert(key, Some(Invite::read(file)));
            n.mails[0].header.attachments = vec![att];
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    /// The message being written: to whom, its subject and its file.
    fn written(&mut self) -> Option<(String, String, String)> {
        self.mirador.read_with(self.cx, |n, cx| {
            let composer = n.compose.as_ref()?;
            let to = composer.chips[0].join(", ");
            let subject = composer.subject.read(cx).text().to_string();
            let file = composer.files.first()?;
            assert_eq!(file.mime, "text/calendar");
            Some((to, subject, String::from_utf8(file.bytes.clone()).unwrap()))
        })
    }
}

#[test]
fn an_invitation_is_opened_by_the_system_until_there_is_a_calendar() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.receives(&invitation("REQUEST", 0, "me@example.com", ""));
    open.sees("Button", "Add to Calendar");
    assert!(!open.has("RadioButton", "Accept"));
}

#[test]
fn an_invitation_is_accepted_into_the_calendar_and_answered_by_email() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    open.receives(&invitation("REQUEST", 0, "me@example.com", ""));
    open.press("RadioButton", "Accept");
    let (to, subject, file) = open.written().expect("an answer to send");
    assert_eq!(to, "cleo@example.com");
    assert_eq!(subject, "Accepted: Planning");
    assert!(file.contains("METHOD:REPLY") && file.contains("PARTSTAT=ACCEPTED"));
    open.synced();
    let kept = open.file();
    assert!(
        kept.contains("PARTSTAT=ACCEPTED") && !kept.contains("METHOD"),
        "{kept}"
    );

    // While that is being written there is no other answer.
    open.press("RadioButton", "Decline");
    assert!(
        open.notice().starts_with("Finish the message"),
        "{}",
        open.notice()
    );
    open.mirador.clone().update(open.cx, |n, cx| {
        n.compose = None;
        cx.notify();
    });
    open.cx.run_until_parked();

    // It moved: the user is asked again, and the calendar has the new time once answered.
    let moved = invitation("REQUEST", 1, "me@example.com", "LOCATION:Room 9\r\n");
    open.receives(&moved);
    let accept = open.sees("RadioButton", "Accept");
    assert_eq!(accept.selected(), Some(false));
    open.press("RadioButton", "Maybe");
    assert_eq!(open.written().unwrap().1, "Maybe: Planning");
    open.synced();
    let kept = open.file();
    assert!(
        kept.contains("Room 9") && kept.contains("PARTSTAT=TENTATIVE"),
        "{kept}"
    );
    let maybe = open.sees("RadioButton", "Maybe");
    assert_eq!(maybe.selected(), Some(true));
    open.mirador
        .clone()
        .update(open.cx, |n, _| n.compose = None);

    // It is called off.
    open.receives(&invitation("CANCEL", 2, "me@example.com", ""));
    assert!(!open.has("RadioButton", "Accept"));
    open.press("Button", "Remove from Calendar");
    open.synced();
    assert!(open.server.paths().is_empty());
    assert!(!open.has("Button", "Remove from Calendar"));
}

#[test]
fn the_calendars_server_answers_for_the_address_it_knows() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    open.receives(&invitation("REQUEST", 0, "ann@example.com", ""));
    open.press("RadioButton", "Accept");
    assert!(open.written().is_none(), "the server sends it");
    open.synced();
    assert!(open.file().contains("PARTSTAT=ACCEPTED"));
    open.press("Button", "Open in Calendar");
    open.sees("Dialog", "Planning");
}

#[test]
fn an_invitation_declined_is_put_in_no_calendar_and_an_event_for_others_can_be_added() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    open.receives(&invitation("REQUEST", 0, "me@example.com", ""));
    open.press("RadioButton", "Decline");
    assert_eq!(open.written().unwrap().1, "Declined: Planning");
    open.synced();
    assert!(open.server.paths().is_empty());
    open.mirador
        .clone()
        .update(open.cx, |n, _| n.compose = None);

    open.receives(&invitation("PUBLISH", 0, "someone@example.com", ""));
    open.press("Button", "Add to Calendar");
    assert_eq!(open.notice(), "Added to Work & play.");
    open.synced();
    assert!(open.file().contains("SUMMARY:Planning"));
    open.sees("Button", "Open in Calendar");
}

// ------------------------------------------------- a sign-in on the provider's own page

impl<'a> Open<'a> {
    /// The same window, with a copy of the app Microsoft and Google know.
    fn registered(app: &'a mut gpui::TestAppContext, provided: &Arc<Provided>) -> Self {
        let mut open = Self::new(app);
        let (server, passwords) = (provided.clone(), open.passwords.clone());
        open.desk(|desk, cx| {
            desk.ask(server, passwords, cx);
            desk.register();
        });
        open.press("Button", "Calendar");
        open
    }

    /// What the page the browser was sent to was asked.
    fn page(
        &self,
    ) -> (
        mirador_calendar::Url,
        std::collections::HashMap<String, String>,
    ) {
        let url = self.cx.opened_url().expect("a page in the browser");
        let url = mirador_calendar::Url::parse(&url).unwrap();
        let asked = url.query_pairs().into_owned().collect();
        (url, asked)
    }

    /// The browser comes back with `more`: the page it is shown.
    fn comes_back(&mut self, more: &str) -> String {
        let (_, asked) = self.page();
        let back = mirador_calendar::Url::parse(&asked["redirect_uri"]).unwrap();
        let port = back.port().unwrap();
        let ask = |path: &str| {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(stream, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            stream
        };
        // An icon, and someone who does not know the state: neither ends the wait.
        let _icon = ask("/favicon.ico");
        let _other = ask("/?state=guess&code=stolen");
        let mut stream = ask(&format!("/?state={}&{more}", asked["state"]));
        self.synced();
        let mut page = String::new();
        stream.read_to_string(&mut page).unwrap();
        page
    }
}

fn provided(calendars: Arc<dyn Transport>, token: &'static str) -> Arc<Provided> {
    Arc::new(Provided {
        calendars,
        token,
        lasts: 3600,
        email: "ann@example.com",
        forms: Default::default(),
        ended: false.into(),
    })
}

#[test]
fn a_microsoft_account_signs_in_on_its_page_and_syncs_both_ways() {
    let mut app = gpui::TestAppContext::single();
    let graph = Arc::new(FakeGraph::default());
    let provided = provided(graph.clone(), fake_graph::TOKEN);
    let mut open = Open::registered(&mut app, &provided);
    open.press("Button", "Add a calendar");
    open.press("Button", "Microsoft 365 or Outlook.com");
    open.sees("Status", "Waiting for your browser");
    let (page, asked) = open.page();
    assert_eq!(page.host_str(), Some("login.microsoftonline.com"));
    assert!(asked["scope"].contains("https://graph.microsoft.com/Calendars.ReadWrite"));
    assert!(!asked["scope"].contains("Mail"), "{}", asked["scope"]);
    assert_eq!(asked["code_challenge_method"], "S256");
    assert!(asked["redirect_uri"].starts_with("http://localhost:"));
    // The same page again, not another sign-in.
    open.press("Button", "Open the page again");
    assert_eq!(open.page().1["state"], asked["state"]);

    let shown = open.comes_back("code=the-code");
    assert!(shown.starts_with("HTTP/1.1 200 OK"), "{shown}");
    open.sees("Button", "Synced at");
    assert!(!open.has("Dialog", "Sign in with Microsoft"));
    let form = provided.forms.lock().unwrap()[0].clone();
    assert_eq!(form["code"], "the-code");
    assert_eq!(form["client_id"], "the-app");
    assert!(!form["code_verifier"].is_empty() && !form.contains_key("client_secret"));
    // What is kept is the lasting sign-in, never the access.
    assert_eq!(open.passwords.kept(), ["refresh-1"]);

    open.keys("c");
    open.types("Plan the week");
    open.keys("secondary-enter");
    open.synced();
    {
        let state = graph.state.lock().unwrap();
        let (_, event) = state.events.values().next().expect("the event there");
        assert_eq!(event["subject"], "Plan the week");
    }
    // Its card opens and it is changed by the address it has there now.
    open.keys("a");
    open.press("ListItem", "Plan the week");
    open.press("Button", "Edit");
    open.keys("secondary-a");
    open.types("Plan the month");
    // One reminder is all there is there, so another takes its place.
    assert!(!open.has("Button", "Add a reminder"));
    open.press("Button", "Change the reminder");
    open.press("MenuItem", "1 hour before");
    open.keys("secondary-enter");
    open.synced();
    {
        let state = graph.state.lock().unwrap();
        assert_eq!(state.events.len(), 1);
        let (_, event) = state.events.values().next().unwrap();
        assert_eq!(event["reminderMinutesBeforeStart"], 60);
    }
    open.sees("ListItem", "Plan the month");
    // One access did for all of it.
    assert_eq!(provided.forms.lock().unwrap().len(), 1);
}

#[test]
fn a_sign_in_that_ended_is_made_again_as_the_same_account() {
    let mut app = gpui::TestAppContext::single();
    let graph = Arc::new(FakeGraph::default());
    let provided = Arc::new(Provided {
        // Each access is over as soon as it is given.
        lasts: 0,
        ..Arc::into_inner(provided(graph.clone(), fake_graph::TOKEN)).unwrap()
    });
    let mut open = Open::registered(&mut app, &provided);
    open.press("Button", "Add a calendar");
    open.press("Button", "Microsoft 365 or Outlook.com");
    let shown = open.comes_back("error=access_denied");
    assert!(shown.starts_with("HTTP/1.1 200 OK"), "{shown}");
    open.sees("Alert", "The sign-in was not allowed.");
    assert!(open.desk(|desk, _| desk.book().sources().is_empty()));
    open.press("Button", "Try again");
    open.comes_back("code=the-code");
    open.sees("Button", "Synced at");
    // Renewed for each sync, and the newest sign-in kept.
    open.keys("secondary-r");
    open.synced();
    let count = provided.forms.lock().unwrap().len();
    assert!(count > 1);
    assert_eq!(open.passwords.kept(), [format!("refresh-{count}")]);

    provided.ended.store(true, Ordering::Relaxed);
    open.keys("secondary-r");
    open.synced();
    open.press("Button", "Sign in");
    assert_eq!(open.page().1["login_hint"], "ann@example.com");
    // Leaving the sheet stops the waiting: nobody is at the port any more.
    open.press("Button", "Cancel");
    open.synced();
    let (_, asked) = open.page();
    let port = mirador_calendar::Url::parse(&asked["redirect_uri"]).unwrap();
    let port = port.port().unwrap();
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());

    provided.ended.store(false, Ordering::Relaxed);
    open.press("Button", "Sign in");
    open.comes_back("code=the-code");
    open.sees("Button", "Synced at");
    assert!(!open.has("Button", "Sign in"));
    assert_eq!(open.desk(|desk, _| desk.book().sources().len()), 1);
}

#[test]
fn a_google_account_signs_in_on_its_page() {
    let mut app = gpui::TestAppContext::single();
    let google = Arc::new(fake::Fake::new(Default::default()));
    google.state.lock().unwrap().token = Some("key".into());
    let provided = provided(google.clone(), "key");
    let mut open = Open::registered(&mut app, &provided);
    let soon = SignedDuration::from_hours(2);
    google.write(&format!("{WORK}a.ics"), &event("a", "Lunch", soon, ""));
    open.press("Button", "Add a calendar");
    // A password would not do: an address of Google's goes to its page.
    open.press("Button", "Another account");
    open.types("ann@gmail.com");
    open.keys("tab");
    open.types("secret");
    open.press("Button", "Add");
    let (page, asked) = open.page();
    assert_eq!(page.host_str(), Some("accounts.google.com"));
    assert_eq!(asked["login_hint"], "ann@gmail.com");
    assert_eq!(asked["access_type"], "offline");
    assert!(asked["redirect_uri"].starts_with("http://127.0.0.1:"));
    open.comes_back("code=the-code");
    open.sees("Button", "Synced at");
    open.keys("a");
    open.sees("ListItem", "Lunch");
    let asked = google.asked();
    assert!(asked.contains(&"PROPFIND /caldav/v2/ann@example.com/user".to_string()));
}

#[test]
fn a_copy_nobody_registered_offers_no_page() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    assert!(!open.has("Button", "Microsoft 365 or Outlook.com"));
    open.sees("Button", "Another account");
    // Google's opens a form in place of a page: an app password does there.
    open.press("Button", "Google Calendar");
    open.sees("PasswordInput", "App password");
    assert!(!open.has("Button", "Sign in on Google’s page instead"));
    assert!(open.cx.opened_url().is_none());
}

// ---------------------------------------------------- Google, with an app password

const GOOGLE_USER: &str = "PROPFIND /calendar/dav/ann@gmail.com/user";

impl Open<'_> {
    /// Google knows ann@gmail.com by this app password, and has a lunch of theirs.
    fn google_takes(&self, password: &str) {
        let soon = SignedDuration::from_hours(2);
        self.server
            .write(&format!("{WORK}a.ics"), &event("a", "Lunch", soon, ""));
        let mut state = self.server.state.lock().unwrap();
        state.user = "ann@gmail.com".into();
        state.password = password.into();
    }

    /// The mail account signs in at Gmail with an app password, and did before. Its id.
    fn gmail(&mut self, password: &str) -> String {
        let id = self.mirador.update(self.cx, |n, _| {
            let account = &mut n.settings.accounts[0];
            account.servers = Some(crate::servers::Servers::gmail("ann@gmail.com"));
            account.id.clone()
        });
        self.passwords.keep_of_mail(&id, password);
        id
    }

    /// The row of the mail account in the sheet: the slim sidebar has one of that name too.
    fn press_mail_account(&mut self) {
        let tree = self.tree();
        let sheet = tree.expect("Dialog", "Add a calendar");
        let own = |n: &A11yNode| n.role() == "Button" && n.label() == Some("me@example.com");
        let row = tree.descendants(&sheet).into_iter().find(own);
        press(self.cx, &row.expect("the mail account"));
        self.cx.run_until_parked();
    }
}

#[test]
fn a_gmail_accounts_app_password_opens_its_calendars() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.google_takes("abcdefghijklmnop");
    open.gmail("abcd efgh ijkl mnop");
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    open.press_mail_account();
    open.sees("Button", "Synced at");
    assert!(!open.over());
    assert!(open.cx.opened_url().is_none());
    let asked = open.server.asked();
    assert_eq!(asked[0], GOOGLE_USER);
    // The mail's own is used, and no copy of it is made.
    assert_eq!(open.passwords.names().len(), 1);
    open.keys("a");
    open.sees("ListItem", "Lunch");

    // Both ways: what is added here is there.
    open.keys("c");
    open.types("Plan the week");
    open.keys("secondary-enter");
    open.synced();
    assert_eq!(open.server.paths().len(), 2);
    let invites = open.desk(|desk, _| desk.book().sources()[0].invites);
    assert!(invites, "Google sends the invitations itself");
}

#[test]
fn a_gmail_account_from_before_is_offered_its_calendars_with_one_press() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.google_takes("abcdefghijklmnop");
    let id = open.gmail("abcdefghijklmnop");
    open.desk(|desk, cx| desk.sync_all(cx));
    open.synced();
    // Not by themselves: the user is asked.
    assert!(open.server.asked().is_empty());
    open.press("Button", "Calendar");
    open.press("Button", "Add them");
    open.sees("Button", "Synced at");
    assert!(!open.over() && !open.has("Button", "Add them"));
    assert!(calendar::prefs().with_mail.contains(&id));
    // Taken off, they are not offered again.
    open.desk(|desk, cx| {
        let source = desk.book().sources()[0].id.clone();
        desk.remove_source(&source, cx);
        desk.sync_all(cx);
    });
    open.synced();
    assert_eq!(sources(&mut open), 0);
    assert!(!open.has("Button", "Add them"));
}

#[test]
fn a_gmail_accounts_calendars_not_wanted_are_not_offered_again() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.google_takes("abcdefghijklmnop");
    open.gmail("abcdefghijklmnop");
    open.press("Button", "Calendar");
    open.press("Button", "No thanks");
    assert!(!open.has("Button", "Add them"));
    assert!(open.server.asked().is_empty());
    // They can still be added by hand.
    open.press("Button", "Add a calendar");
    open.press_mail_account();
    open.sees("Button", "Synced at");
    assert_eq!(sources(&mut open), 1);
}

#[test]
fn a_gmail_account_brings_its_calendars_and_takes_them_with_it() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.google_takes("abcdefghijklmnop");
    let id = open.gmail("abcdefghijklmnop");
    let signs_in = |open: &mut Open, password: &str| {
        open.passwords.keep_of_mail(&id, password);
        let (id, password) = (id.clone(), password.to_string());
        open.mirador.update(open.cx, |n, cx| {
            n.keep_imap_account(
                Some(id),
                "me@example.com".into(),
                crate::imap_mail::Credential::Password(password),
                None,
                crate::servers::Servers::gmail("ann@gmail.com"),
                false,
                cx,
            )
            .unwrap();
        });
        open.synced();
    };
    signs_in(&mut open, "abcdefghijklmnop");
    let told = "The calendars of me@example.com are in Calendar.";
    assert_eq!(open.notice(), told);
    assert_eq!(sources(&mut open), 1);
    open.press("Button", "Calendar");
    open.sees("Button", "Synced at");
    assert!(!open.has("Button", "Add them"));

    // The app password was taken back. The mail gets a new one, and the calendars with it.
    open.server.state.lock().unwrap().password = "ponmlkjihgfedcba".into();
    open.keys("secondary-r");
    open.synced();
    open.sees("Button", "Sign in");
    signs_in(&mut open, "ponmlkjihgfedcba");
    open.press("Button", "Calendar");
    assert!(!open.has("Button", "Sign in"));
    open.sees("Button", "Synced at");

    let gone = id.clone();
    open.mirador
        .update(open.cx, |n, cx| n.remove_account(gone, cx));
    open.synced();
    assert_eq!(sources(&mut open), 0);
    assert!(calendar::prefs().with_mail.is_empty());
}

#[test]
fn a_refused_app_password_is_asked_for_again_where_it_can_be_made() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.google_takes("abcdefghijklmnop");
    open.gmail("an old one");
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    open.press_mail_account();
    // Its address is there already, and the keyboard is in the password.
    open.sees("Dialog", "Google Calendar");
    open.sees("Alert", "Google did not take that app password.");
    open.press("Link", "Make an app password");
    let page = open.cx.opened_url().unwrap();
    assert_eq!(page, "https://myaccount.google.com/apppasswords");
    open.press("PasswordInput", "App password");
    open.types("guess");
    open.press("Button", "Add");
    open.sees("Alert", "Google did not take that app password.");
    open.press("PasswordInput", "App password");
    open.keys("secondary-a");
    open.types("abcd efgh ijkl mnop");
    open.press("Button", "Add");
    open.sees("Button", "Synced at");
    assert!(!open.over());
    assert_eq!(sources(&mut open), 1);
}

#[test]
fn a_google_account_is_added_with_an_app_password_alone() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.google_takes("abcdefghijklmnop");
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    open.press("Button", "Google Calendar");
    open.types("ann");
    open.keys("tab");
    open.types("abcdefghijklmnop");
    open.press("Button", "Add");
    open.sees("Alert", "Enter the whole address");
    open.press("TextInput", "Google address");
    open.keys("secondary-a");
    open.types("ann@gmail.com");
    // Nobody answers: that is what is said, and the form stays.
    open.server.state.lock().unwrap().offline = true;
    open.press("Button", "Add");
    open.sees("Alert", "The server cannot be reached.");
    open.server.state.lock().unwrap().offline = false;
    open.press("Button", "Add");
    open.sees("Button", "Synced at");
    assert_eq!(open.passwords.kept(), ["abcdefghijklmnop"]);

    // It ends there: the sheet that asks for a new one says where to make it.
    open.server.state.lock().unwrap().password = "ponmlkjihgfedcba".into();
    open.keys("secondary-r");
    open.synced();
    open.press("Button", "Sign in");
    open.sees("Link", "Make an app password");
    open.press("PasswordInput", "App password");
    open.types("ponmlkjihgfedcba");
    open.keys("enter");
    open.synced();
    open.sees("Button", "Synced at");
    assert_eq!(open.passwords.kept(), ["ponmlkjihgfedcba"]);
}

#[test]
fn a_google_address_among_the_other_accounts_works_too() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.google_takes("abcdefghijklmnop");
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    open.press("Button", "Another account");
    open.types("ann@gmail.com");
    open.keys("tab");
    open.types("my own password");
    open.press("Button", "Add");
    // The form that says what Google takes, with the address as typed.
    open.sees("Dialog", "Google Calendar");
    open.sees("Alert", "Google did not take that app password.");
    open.keys("secondary-a");
    open.types("abcdefghijklmnop");
    open.press("Button", "Add");
    open.sees("Button", "Synced at");
    assert_eq!(sources(&mut open), 1);
}

#[test]
fn a_google_calendar_is_added_by_its_secret_link() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    let file = "/calendar/ical/ann/private-1/basic.ics";
    let soon = SignedDuration::from_hours(2);
    open.server.state.lock().unwrap().open = Some(file.into());
    open.server.write(file, &event("a", "Lunch", soon, ""));
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    open.press("Button", "Google Calendar");
    open.press("Button", "No app password?");
    open.press("Link", "Open Google Calendar’s settings");
    let page = open.cx.opened_url().unwrap();
    assert!(page.starts_with("https://calendar.google.com/"), "{page}");
    open.press("TextInput", "Secret address in iCal format");
    open.types("not a link");
    open.press("Button", "Add");
    open.sees("Alert", "That is not a link to a calendar.");
    open.keys("secondary-a");
    open.types(&format!("https://calendar.google.com{file}"));
    open.press("Button", "Add");
    open.synced();
    open.sees("Button", "Synced at");
    open.keys("a");
    open.sees("ListItem", "Lunch");
}

#[test]
fn an_accounts_own_password_syncs_from_the_keychain() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.desk(|desk, _| desk.use_keychain());
    let soon = SignedDuration::from_hours(2);
    let server = open.server.clone();
    server.write(&format!("{WORK}a.ics"), &event("a", "Lunch", soon, ""));
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    open.press("Button", "Another account");
    open.fill("ann", "secret");
    open.press("Button", "Add");
    open.sees("Button", "Synced at");
    open.keys("a");
    open.sees("ListItem", "Lunch");
    // The next sync reads it from there again.
    server.write(&format!("{WORK}b.ics"), &event("b", "Dinner", soon, ""));
    open.keys("secondary-r");
    open.synced();
    open.sees("ListItem", "Dinner");
    assert!(!open.has("Button", "Sign in"));
}

#[test]
fn an_open_email_s_page_goes_while_the_calendar_shows() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.mirador.update(open.cx, |n, cx| {
        n.mails[0].row.html = Some("<p>an email</p>".into());
        n.mails[0].row.loaded = true;
        n.open(0);
        n.open_selected(cx);
    });
    redraw(open.cx);
    let on_top = |open: &mut Open| open.mirador.read_with(open.cx, |n, _| n.original_shown());
    assert!(on_top(&mut open));
    // Drawn by the system over all the app draws, so it has to be told to go.
    open.press("Button", "Calendar");
    assert!(!on_top(&mut open));
    open.mirador.update(open.cx, |n, cx| n.leave_calendar(cx));
    redraw(open.cx);
    assert!(on_top(&mut open));
}

#[test]
fn a_mail_account_s_password_adds_its_calendars() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    let id = open.mirador.update(open.cx, |n, _| {
        n.settings.accounts[0].servers = Some(super::app_tests::imap_servers("ann"));
        n.settings.accounts[0].id.clone()
    });
    open.passwords.keep_of_mail(&id, "secret");
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    // In the sheet: the slim sidebar has a button of that name too.
    let tree = open.tree();
    let sheet = tree.expect("Dialog", "Add a calendar");
    let account = tree
        .descendants(&sheet)
        .into_iter()
        .find(|n| n.role() == "Button" && n.label() == Some("me@example.com"));
    press(open.cx, &account.expect("the mail account"));
    open.cx.run_until_parked();
    open.sees("Button", "Synced at");
    // The mail's own is used, and no copy of it is made.
    assert_eq!(open.passwords.names().len(), 1);
}

/// One calendar's address shows it alone: from the account's menu, all of them show, and the
/// one there was stays as it was.
#[test]
fn an_account_of_one_calendar_shows_all_of_them_when_asked() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::new(&mut app);
    open.press("Button", "Calendar");
    open.press("Button", "Add a calendar");
    open.press("Button", "Another account");
    open.types("ann");
    open.keys("tab");
    open.types("secret");
    open.keys("tab");
    open.types(&format!("https://cal.example.com{WORK}"));
    open.press("Button", "Add");
    open.sees("CheckBox", "Work & play");
    assert!(!open.has("CheckBox", "shared"));
    let had = open.desk(|desk, _| desk.book().calendars()[0].id.clone());

    open.press("Button", "Options for ann");
    open.press("MenuItem", "Show all of its calendars");
    open.sees("CheckBox", "shared");
    open.sees("CheckBox", "Work & play");
    open.sees("Button", "Synced at");
    assert!(!open.has("Dialog", "Edit the account"));
    let there = open.desk(|desk, _| desk.book().calendars().iter().any(|c| c.id == had));
    assert!(there && open.desk(|desk, _| desk.book().sources().len()) == 1);
    // It has them all now, so there is nothing more to offer.
    open.press("Button", "Options for ann");
    assert!(!open.has("MenuItem", "Show all of its calendars"));
}

#[test]
fn an_account_s_address_and_password_can_be_changed() {
    let mut app = gpui::TestAppContext::single();
    let mut open = Open::signed_in(&mut app);
    let edit = |open: &mut Open| {
        open.press("Button", "Options for ann");
        open.press("MenuItem", "Edit the account");
    };
    // To one calendar, by its address: the password is the one there is.
    edit(&mut open);
    open.keys("secondary-a");
    open.types(&format!("https://cal.example.com{WORK}"));
    open.press("Button", "Save");
    assert!(!open.has("Dialog", "Edit the account"));
    open.synced();
    assert!(!open.has("CheckBox", "shared"));
    // And back, by the server's name.
    edit(&mut open);
    open.keys("secondary-a");
    open.types("cal.example.com");
    open.press("Button", "Save");
    open.synced();
    open.sees("CheckBox", "shared");
    // Another server is not sent the password of this one.
    open.server.asked();
    edit(&mut open);
    open.keys("secondary-a");
    open.types("dav.example.org");
    open.press("Button", "Save");
    open.sees("Alert", "Enter the password.");
    assert!(open.server.asked().is_empty());
    // A wrong one is said to be, and the account stays as it was.
    open.keys("tab");
    open.keys("tab");
    open.types("guess");
    open.press("Button", "Save");
    open.sees("Alert", "The server did not take the password.");
    open.press("Button", "Cancel");
    open.keys("secondary-r");
    open.synced();
    open.sees("Button", "Synced at");
    // Only the password is new.
    open.server.state.lock().unwrap().password = "newer".into();
    edit(&mut open);
    open.keys("tab");
    open.keys("tab");
    open.types("newer");
    open.press("Button", "Save");
    open.synced();
    open.sees("Button", "Synced at");
    assert_eq!(open.passwords.kept(), ["newer"]);
}

// ------------------------------------------ the calendars of a Microsoft account's mail

/// An account whose mail signed in at Microsoft before, in a registered copy of the app that
/// keeps its sign-ins as the app does. Its id.
fn microsoft_mail(open: &mut Open, provided: &Arc<Provided>) -> String {
    let passwords = open.passwords.clone();
    let server = provided.clone();
    open.desk(|desk, cx| {
        desk.ask(server, passwords, cx);
        desk.register();
        desk.use_keychain();
    });
    as_microsoft(&open.mirador, open.cx)
}

/// Its mail signs in, as Microsoft's page gives it.
fn mail_signs_in(open: &mut Open, id: &str) {
    let id = id.to_string();
    open.mirador.update(open.cx, |n, cx| {
        let config = crate::microsoft::Config::new("0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0");
        let tokens =
            crate::microsoft::Tokens::new(config.unwrap(), "of-the-mail".into(), String::new());
        let servers = crate::microsoft::servers("me@example.com");
        let credential = crate::imap_mail::Credential::Microsoft(Arc::new(tokens));
        n.keep_imap_account(
            Some(id),
            "me@example.com".into(),
            credential,
            None,
            servers,
            false,
            cx,
        )
        .unwrap();
    });
    open.synced();
}

fn sources(open: &mut Open) -> usize {
    open.desk(|desk, _| desk.book().sources().len())
}

#[test]
fn a_microsoft_accounts_calendars_come_with_its_mail() {
    let mut app = gpui::TestAppContext::single();
    let graph = Arc::new(FakeGraph::default());
    let provided = provided(graph.clone(), fake_graph::TOKEN);
    let mut open = Open::new(&mut app);
    let id = microsoft_mail(&mut open, &provided);
    mail_signs_in(&mut open, &id);
    assert_eq!(
        open.notice(),
        "The calendars of me@example.com are in Calendar."
    );
    // No page, and the sign-in of the mail as it is kept for it.
    assert!(open.cx.opened_url().is_none());
    let form = provided.forms.lock().unwrap()[0].clone();
    assert_eq!(form["refresh_token"], "of-the-mail");
    assert!(form["scope"].contains("Calendars.ReadWrite"));
    // Only read: the mail renews its own.
    let kept = crate::microsoft::stored_refresh_token(&id).unwrap();
    assert_eq!(kept.as_deref(), Some("of-the-mail"));

    open.press("Button", "Calendar");
    open.sees("Button", "Synced at");
    open.keys("c");
    open.types("Plan the week");
    open.keys("secondary-enter");
    open.synced();
    assert_eq!(graph.state.lock().unwrap().events.len(), 1);

    // Taken off by the user, they do not come again: not by themselves, nor as the mail
    // signs in again.
    open.desk(|desk, cx| {
        let source = desk.book().sources()[0].id.clone();
        desk.remove_source(&source, cx);
        desk.sync_all(cx);
    });
    open.synced();
    mail_signs_in(&mut open, &id);
    assert_eq!(sources(&mut open), 0);
    assert!(!open.has("Button", "Add them"));
    // Asked for, they do, still without a page.
    open.press("Button", "Add a calendar");
    let tree = open.tree();
    let sheet = tree.expect("Dialog", "Add a calendar");
    let theirs = tree.descendants(&sheet).into_iter();
    let theirs = { theirs }.find(|n| n.role() == "Button" && n.label() == Some("me@example.com"));
    press(open.cx, &theirs.expect("the mail account"));
    open.synced();
    open.sees("Button", "Synced at");
    assert!(open.cx.opened_url().is_none());
    assert!(!open.over());
}

#[test]
fn an_account_from_before_is_offered_its_calendars_once() {
    let mut app = gpui::TestAppContext::single();
    let graph = Arc::new(FakeGraph::default());
    let provided = provided(graph, fake_graph::TOKEN);
    // Its sign-in was for the mail alone, which Microsoft says so.
    provided.ended.store(true, Ordering::Relaxed);
    let mut open = Open::new(&mut app);
    let id = microsoft_mail(&mut open, &provided);
    mail_signs_in(&mut open, &id);
    assert_eq!(sources(&mut open), 0);
    assert_eq!(open.notice(), "");
    open.press("Button", "Calendar");
    open.press("Button", "Add them");
    let (page, asked) = open.page();
    assert_eq!(page.host_str(), Some("login.microsoftonline.com"));
    assert_eq!(asked["login_hint"], "me@example.com");
    provided.ended.store(false, Ordering::Relaxed);
    open.comes_back("code=the-code");
    open.sees("Button", "Synced at");
    assert_eq!(sources(&mut open), 1);
    // Signed in on the page of the calendars, it stands by itself.
    let needs = |open: &mut Open| open.desk(|desk, _| desk.needs_mail(&id));
    assert!(!needs(&mut open));
}

#[test]
fn calendars_not_wanted_are_not_offered_again() {
    let mut app = gpui::TestAppContext::single();
    let provided = provided(Arc::new(FakeGraph::default()), fake_graph::TOKEN);
    provided.ended.store(true, Ordering::Relaxed);
    let mut open = Open::new(&mut app);
    let id = microsoft_mail(&mut open, &provided);
    mail_signs_in(&mut open, &id);
    open.press("Button", "Calendar");
    open.sees("Button", "Add them");
    open.press("Button", "No thanks");
    assert!(!open.has("Button", "Add them"));
    provided.ended.store(false, Ordering::Relaxed);
    open.desk(|desk, cx| desk.sync_all(cx));
    open.synced();
    assert_eq!(sources(&mut open), 0);
    assert!(!open.has("Button", "Add them"));
}

#[test]
fn calendars_that_could_not_be_reached_come_later() {
    let mut app = gpui::TestAppContext::single();
    let graph = Arc::new(FakeGraph::default());
    let provided = provided(graph.clone(), fake_graph::TOKEN);
    let mut open = Open::new(&mut app);
    let id = microsoft_mail(&mut open, &provided);
    let passwords = open.passwords.clone();
    // Nobody answers there.
    let nobody = open.server.clone();
    nobody.state.lock().unwrap().offline = true;
    open.desk(|desk, cx| {
        desk.ask(nobody, passwords, cx);
        desk.use_keychain();
    });
    mail_signs_in(&mut open, &id);
    open.press("Button", "Calendar");
    assert_eq!(sources(&mut open), 0);
    assert!(!open.has("Button", "Add them"));
    let passwords = open.passwords.clone();
    open.desk(|desk, cx| {
        desk.ask(provided, passwords, cx);
        desk.use_keychain();
        desk.sync_all(cx);
    });
    open.synced();
    assert_eq!(sources(&mut open), 1);
}

#[test]
fn signing_out_of_the_mail_takes_the_calendars_that_came_with_it() {
    let mut app = gpui::TestAppContext::single();
    let provided = provided(Arc::new(FakeGraph::default()), fake_graph::TOKEN);
    let mut open = Open::new(&mut app);
    let id = microsoft_mail(&mut open, &provided);
    mail_signs_in(&mut open, &id);
    open.desk(|desk, cx| desk.add_here("Family", 0x3366ff, cx));
    assert_eq!(sources(&mut open), 2);
    assert!(calendar::prefs().with_mail.contains(&id));
    open.mirador
        .update(open.cx, |n, cx| n.remove_account(id.clone(), cx));
    open.synced();
    // Those of this computer stay.
    let left = open.desk(|desk, _| desk.book().sources().to_vec());
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].kind, mirador_calendar::book::Kind::Here);
    assert!(calendar::prefs().with_mail.is_empty());
}

#[test]
fn signing_in_again_asks_for_the_calendars_here_until_it_is_turned_down() {
    let mut app = gpui::TestAppContext::single();
    let provided = provided(Arc::new(FakeGraph::default()), fake_graph::TOKEN);
    let mut open = Open::new(&mut app);
    let id = microsoft_mail(&mut open, &provided);
    let asks = |open: &mut Open| {
        let asks = |n: &Mirador, cx: &gpui::App| n.asks_for_calendars(&id, cx);
        open.mirador.read_with(open.cx, asks)
    };
    // An account without calendars here: its organization may not allow them.
    assert!(!asks(&mut open));
    mail_signs_in(&mut open, &id);
    assert!(asks(&mut open));
    // Turned down: the mail alone the next time, so that it is not lost over them.
    open.mirador
        .update(open.cx, |n, _| n.not_with_calendars(&id));
    assert!(!asks(&mut open));
    // Its sign-in ended, then it signed in again: its calendars go on by themselves.
    provided.ended.store(true, Ordering::Relaxed);
    open.press("Button", "Calendar");
    open.desk(|desk, cx| desk.mail_signed_in(&id, cx));
    open.synced();
    open.sees("Button", "Sign in");
    provided.ended.store(false, Ordering::Relaxed);
    mail_signs_in(&mut open, &id);
    open.sees("Button", "Synced at");
    assert!(!open.has("Button", "Sign in"));
    assert!(asks(&mut open));
}
