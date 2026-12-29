//! Quick actions run on conversations of servers in memory (in GPUI's test app, as
//! `app_tests`): each step and its opposite, several accounts, what is left alone and said,
//! and what Undo takes back.

use super::bulk_tests::both_connected;
use super::*;
use crate::quick_actions::{QuickAction, Remind, Then};
use mirador_core::testing::Fake;
use std::sync::atomic::Ordering;

/// Work has GitHub, Todo, Urgent and Later; home has all but GitHub.
fn servers() -> [Arc<Fake>; 2] {
    let now = chrono::Utc::now().timestamp_millis();
    let make = |email: &str, name: &str, folders: &[(&str, &str)]| {
        let fake = Fake::new(email);
        for (id, label) in folders {
            let label = match *id {
                "github" => mail::Label::new(*id, *label),
                _ => mail::Label::tag(*id, *label),
            };
            fake.labels.lock().unwrap().push(label);
        }
        for (n, labels) in [
            &["INBOX", "UNREAD"][..],
            &["INBOX", "STARRED", "later"],
            &["INBOX", "UNREAD", "todo"],
            &["STARRED", "UNREAD"],
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("{name}{n}");
            fake.add(Fake::thread(&id, labels, now - 60_000 * n as i64));
        }
        fake
    };
    let tags = [("todo", "Todo"), ("urgent", "Urgent"), ("later", "Later")];
    let work = [&[("github", "GitHub")][..], &tags].concat();
    [
        make("me@work.example", "w", &work),
        make("me@home.example", "h", &tags),
    ]
}

fn show(mirador: &Entity<Mirador>, view: View, cx: &mut gpui::VisualTestContext) {
    mirador.update(cx, |n, cx| n.select_mailbox(view, cx));
    cx.run_until_parked();
}

/// Home opened once, as after a first launch, so that its folders and tags are known; then
/// every inbox.
fn both_listed(mirador: &Entity<Mirador>, ids: &[String], cx: &mut gpui::VisualTestContext) {
    for id in [&ids[1], &ids[0]] {
        mirador.update(cx, |n, cx| n.switch_account(id.clone(), cx));
        cx.run_until_parked();
    }
    show(mirador, View::ALL_INBOXES, cx);
}

fn action(name: &str) -> QuickAction {
    QuickAction {
        id: "quick-1".into(),
        name: name.into(),
        ..Default::default()
    }
}

/// Read, starred, two tags on, one off, and into GitHub.
fn github() -> QuickAction {
    QuickAction {
        read: Some(true),
        star: Some(true),
        add_tags: vec!["Todo".into(), "Urgent".into()],
        remove_tags: vec!["Later".into()],
        then: Then::Move("GitHub".into()),
        ..action("GitHub")
    }
}

/// Picks these conversations and runs the action on them.
fn run(
    mirador: &Entity<Mirador>,
    on: &[&str],
    action: &QuickAction,
    cx: &mut gpui::VisualTestContext,
) {
    crate::quick_actions::set_current(vec![action.clone()]);
    mirador.update(cx, |n, cx| {
        let rows: Vec<usize> = on.iter().map(|id| row(n, id)).collect();
        n.selected = rows[0];
        n.reader_idle = false;
        n.picked = match rows.as_slice() {
            [_] => Default::default(),
            rows => rows.iter().copied().collect(),
        };
        n.run_quick_action(&action.id, cx);
    });
    cx.run_until_parked();
}

fn undo(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) {
    mirador.update(cx, |n, cx| {
        assert!(n.can_undo());
        n.undo(cx)
    });
    cx.run_until_parked();
}

fn row(mirador: &Mirador, id: &str) -> usize {
    mirador
        .mails
        .iter()
        .position(|m| m.id.as_deref() == Some(id))
        .unwrap_or_else(|| panic!("{id} is not listed"))
}

/// The conversation's labels here, sorted, with its read and star state as labels too; and
/// whether the list shows it.
fn here(
    mirador: &Entity<Mirador>,
    id: &str,
    cx: &mut gpui::VisualTestContext,
) -> (Vec<String>, bool) {
    mirador.read_with(cx, |n, _| {
        let row = row(n, id);
        let mail = &n.mails[row];
        let mut labels = mail.labels.clone();
        labels.retain(|l| l != "UNREAD" && l != "STARRED");
        labels.extend(mail.unread.then(|| "UNREAD".into()));
        labels.extend(mail.starred.then(|| "STARRED".into()));
        labels.sort();
        (labels, !n.done[row])
    })
}

/// The conversation's labels on the server, sorted.
fn there(fake: &Fake, id: &str) -> Vec<String> {
    let mut labels = fake.labels_of(id);
    labels.sort();
    labels
}

fn notice(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) -> String {
    let said = |n: &Mirador| n.notice.clone().or_else(|| n.notice_shown.clone());
    mirador.read_with(cx, |n, _| said(n).unwrap_or_default().to_string())
}

#[test]
fn every_step_is_done_to_one_conversation_and_undone() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);

    run(&mirador, &["w0"], &github(), cx);
    let done = ["STARRED", "github", "todo", "urgent"];
    assert_eq!(there(&servers[0], "w0"), done);
    // Read and starred before it was copied anywhere, out of the inbox last.
    let asked: Vec<String> = servers[0]
        .asked()
        .into_iter()
        .map(|(_, what)| what)
        .collect();
    assert_eq!(
        asked.first().map(String::as_str),
        Some("MarkRead"),
        "{asked:?}"
    );
    assert_eq!(
        asked.last().map(String::as_str),
        Some("Archive"),
        "{asked:?}"
    );
    assert!(!here(&mirador, "w0", cx).1, "off the list");
    mirador.read_with(cx, |n, _| {
        assert_eq!(n.undo_said.as_deref(), Some("GitHub: 1 conversation"));
        // On to the next one.
        assert_eq!(n.mails[n.selected].id.as_deref(), Some("w1"));
    });

    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    let back = here(&mirador, "w0", cx);
    assert_eq!(back, (vec!["INBOX".to_string(), "UNREAD".into()], true));
    mirador.read_with(cx, |n, _| assert!(!n.can_undo()));
}

#[test]
fn undo_takes_back_only_what_the_action_changed() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    // w1 is read and starred already, and in Later; w2 has Todo already.
    run(&mirador, &["w1", "w2"], &github(), cx);
    let done = ["STARRED", "github", "todo", "urgent"];
    assert_eq!(there(&servers[0], "w1"), done);
    assert_eq!(there(&servers[0], "w2"), done);
    // One entry in the queue, by the action's name.
    mirador.read_with(cx, |n, _| {
        let rows = queue::Rows::of(&n.jobs, false, Vec::new(), n.history_groups.len());
        assert_eq!(rows.done.len(), 1);
        assert_eq!(rows.done[0].title, "GitHub");
        assert_eq!(rows.done[0].press, Some(queue::Press::Undo));
    });

    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w1"), ["INBOX", "STARRED", "later"]);
    assert_eq!(there(&servers[0], "w2"), ["INBOX", "UNREAD", "todo"]);
    for id in ["w1", "w2"] {
        assert!(here(&mirador, id, cx).1);
        assert_eq!(here(&mirador, id, cx).0, there(&servers[0], id));
    }
}

#[test]
fn a_conversation_moved_where_it_was_already_keeps_that_label_when_undone() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    servers[0].add(Fake::thread("both", &["INBOX", "github"], now));
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let to_github = QuickAction {
        then: Then::Move("GitHub".into()),
        ..action("To do")
    };
    run(&mirador, &["both"], &to_github, cx);
    assert_eq!(there(&servers[0], "both"), ["github"]);
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "both"), ["INBOX", "github"]);
}

/// A reply to a conversation filed before: the folder is on it already, but the reply is in
/// the inbox alone. Without the folder asked for again it would go to Archive.
#[test]
fn one_filed_in_part_goes_into_the_folder_before_it_leaves_the_inbox() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    servers[0].add(Fake::thread("both", &["INBOX", "github"], now));
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    run(&mirador, &["both", "w1"], &to_github(), cx);
    for id in ["both", "w1"] {
        let asked: Vec<String> = (servers[0].asked().into_iter())
            .filter(|(of, _)| of == id)
            .map(|(_, what)| what)
            .collect();
        assert_eq!(asked, ["relabel +[\"github\"] -[]", "Archive"], "{id}");
    }
    assert_eq!(there(&servers[0], "both"), ["github"]);
}

/// Refused, it is as it was: still in the folder with what was filed before.
#[test]
fn one_filed_in_part_keeps_the_folder_when_it_is_refused() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    servers[0].add(Fake::thread("both", &["INBOX", "github"], now));
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    // The server does not know it any more, so it refuses the folder.
    servers[0]
        .threads
        .lock()
        .unwrap()
        .retain(|t| t.id != "both");
    run(&mirador, &["both"], &to_github(), cx);
    let asked = servers[0].asked();
    assert!(asked.iter().all(|(_, what)| what != "Archive"), "{asked:?}");
    let (labels, listed) = here(&mirador, "both", cx);
    assert!(listed, "back in the list");
    assert_eq!(labels, ["INBOX", "github"]);
}

/// Picked with one that is new to the folder: refused, only the new one loses it again.
#[test]
fn one_new_to_the_folder_leaves_it_when_refused_beside_one_filed_in_part() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    servers[0].add(Fake::thread("both", &["INBOX", "github"], now));
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    // The server does not know it any more, so it refuses the folder.
    servers[0].threads.lock().unwrap().retain(|t| t.id != "w0");
    run(&mirador, &["both", "w0"], &to_github(), cx);
    assert_eq!(there(&servers[0], "both"), ["github"]);
    let (labels, listed) = here(&mirador, "w0", cx);
    assert!(listed, "back in the list");
    assert_eq!(labels, ["INBOX", "UNREAD"]);
}

#[test]
fn each_account_goes_by_its_own_folders_and_what_is_left_is_said() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, ids, mirador, cx) = both_connected(&mut app, &servers);
    both_listed(&mirador, &ids, cx);

    run(&mirador, &["w0", "w1", "h0", "h1"], &github(), cx);
    let done = ["STARRED", "github", "todo", "urgent"];
    assert_eq!(there(&servers[0], "w0"), done);
    assert_eq!(there(&servers[0], "w1"), done);
    // Home has no GitHub: nothing at all was changed there (h0, the next one, was opened,
    // so read).
    assert_eq!(there(&servers[1], "h0"), ["INBOX"]);
    assert_eq!(there(&servers[1], "h1"), ["INBOX", "STARRED", "later"]);
    assert!(here(&mirador, "h0", cx).1 && here(&mirador, "h1", cx).1);
    assert_eq!(
        notice(&mirador, cx),
        "2 left as they were: me@home.example has no folder “GitHub”."
    );

    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w1"), ["INBOX", "STARRED", "later"]);

    // Tags both have: done in both, one Undo for all.
    let tag = QuickAction {
        add_tags: vec!["Urgent".into()],
        then: Then::Archive,
        ..action("Urgent")
    };
    run(&mirador, &["w0", "h0"], &tag, cx);
    assert_eq!(there(&servers[0], "w0"), ["UNREAD", "urgent"]);
    assert_eq!(there(&servers[1], "h0"), ["urgent"]);
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[1], "h0"), ["INBOX"]);
}

#[test]
fn with_none_done_only_the_reason_is_said() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, ids, mirador, cx) = both_connected(&mut app, &servers);
    both_listed(&mirador, &ids, cx);
    run(&mirador, &["h0"], &github(), cx);
    assert_eq!(
        notice(&mirador, cx),
        "1 left as it was: me@home.example has no folder “GitHub”."
    );
    let odd = QuickAction {
        add_tags: vec!["Nowhere".into()],
        ..action("Odd")
    };
    run(&mirador, &["w0", "h0"], &odd, cx);
    assert_eq!(
        notice(&mirador, cx),
        "2 left as they were: me@work.example and me@home.example have no label “Nowhere”."
    );
    mirador.read_with(cx, |n, _| assert!(!n.can_undo() && n.undo_window.is_none()));
    let asked = [servers[0].asked(), servers[1].asked()].concat();
    assert!(asked.is_empty(), "{asked:?}");
}

#[test]
fn it_sets_and_never_toggles() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let mark = QuickAction {
        read: Some(false),
        star: Some(false),
        ..action("Again")
    };
    run(&mirador, &["w1", "w2"], &mark, cx);
    assert_eq!(there(&servers[0], "w1"), ["INBOX", "UNREAD", "later"]);
    assert_eq!(there(&servers[0], "w2"), ["INBOX", "UNREAD", "todo"]);
    let asked = servers[0].asked().len();
    run(&mirador, &["w1", "w2"], &mark, cx);
    assert_eq!(notice(&mirador, cx), "Again: nothing to change.");
    assert_eq!(servers[0].asked().len(), asked);
    // The run that changed nothing leaves the one before for Undo.
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w1"), ["INBOX", "STARRED", "later"]);
    assert_eq!(there(&servers[0], "w2"), ["INBOX", "UNREAD", "todo"]);
}

#[test]
fn outside_the_inbox_it_stays_listed_and_a_move_adds_the_folder() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Starred, cx);
    let done = QuickAction {
        read: Some(true),
        then: Then::Archive,
        ..action("Done")
    };
    // w3 is in no inbox: only read. w1 leaves its inbox, still starred.
    run(&mirador, &["w1", "w3"], &done, cx);
    assert_eq!(there(&servers[0], "w1"), ["STARRED", "later"]);
    assert_eq!(there(&servers[0], "w3"), ["STARRED"]);
    assert!(here(&mirador, "w1", cx).1 && here(&mirador, "w3", cx).1);
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w1"), ["INBOX", "STARRED", "later"]);
    assert_eq!(there(&servers[0], "w3"), ["STARRED", "UNREAD"]);

    run(&mirador, &["w1"], &github(), cx);
    let moved = ["INBOX", "STARRED", "github", "todo", "urgent"];
    assert_eq!(there(&servers[0], "w1"), moved);
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w1"), ["INBOX", "STARRED", "later"]);
    assert_eq!(here(&mirador, "w1", cx).0, there(&servers[0], "w1"));
}

#[test]
fn it_does_nothing_in_the_trash_and_undo_ends_with_the_mailbox() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    servers[0].add(Fake::thread("gone", &["TRASH", "UNREAD"], now));
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Trash, cx);
    run(&mirador, &["gone"], &github(), cx);
    assert_eq!(there(&servers[0], "gone"), ["TRASH", "UNREAD"]);

    show(&mirador, View::Inbox, cx);
    let read = QuickAction {
        read: Some(true),
        ..action("Read")
    };
    run(&mirador, &["w0"], &read, cx);
    mirador.read_with(cx, |n, _| assert!(n.can_undo()));
    show(&mirador, View::Starred, cx);
    mirador.read_with(cx, |n, _| assert!(!n.can_undo()));
}

#[test]
fn one_that_cannot_leave_the_inbox_is_left_as_it_was() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    servers[0].refused_threads.lock().unwrap().push("w0".into());
    // Refused: read, star and leaving the inbox. The tags go through, and come off again.
    run(&mirador, &["w0", "w2"], &github(), cx);
    let (labels, listed) = here(&mirador, "w0", cx);
    assert!(listed, "back in the list");
    assert_eq!(labels, ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    let done = ["STARRED", "github", "todo", "urgent"];
    assert_eq!(there(&servers[0], "w2"), done);

    // Retry runs it again on that one.
    servers[0].refused_threads.lock().unwrap().clear();
    mirador.update(cx, |n, cx| {
        let rows = queue::Rows::of(&n.jobs, false, Vec::new(), n.history_groups.len());
        let press = rows.now[0].press.clone().expect("Retry");
        assert!(matches!(press, queue::Press::Retry(_)));
        n.queue_press(press, cx);
    });
    cx.run_until_parked();
    assert_eq!(there(&servers[0], "w0"), done);
}

#[test]
fn offline_the_steps_wait_and_go_out_later() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    servers[0].offline.store(true, Ordering::SeqCst);
    run(&mirador, &["w0", "w1"], &github(), cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    mirador.read_with(cx, |n, _| {
        assert!(n.offline);
        assert!(!n.outbox.changes.is_empty());
    });
    servers[0].offline.store(false, Ordering::SeqCst);
    for _ in 0..60 {
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
    }
    let done = ["STARRED", "github", "todo", "urgent"];
    assert_eq!(there(&servers[0], "w0"), done);
    assert_eq!(there(&servers[0], "w1"), done);
}

/// The conversations snoozed, in every account's list, with whether only without a reply.
fn snoozed(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) -> Vec<(String, bool)> {
    mirador.read_with(cx, |n, _| {
        let away = n.snoozed_away.values().flat_map(|(_, list)| list);
        let mut all: Vec<(String, bool)> = n
            .snoozed
            .iter()
            .chain(away)
            .map(|s| (s.thread_id.clone(), s.no_reply))
            .collect();
        all.sort();
        all
    })
}

fn reminding(remind: Remind) -> QuickAction {
    QuickAction {
        remind: Some(remind),
        ..action("Later")
    }
}

#[test]
fn a_reminder_with_a_move_is_set_and_undone_in_each_account() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, ids, mirador, cx) = both_connected(&mut app, &servers);
    both_listed(&mirador, &ids, cx);
    let tag = QuickAction {
        add_tags: vec!["Urgent".into()],
        ..reminding(Remind::NoReplyInAWeek)
    };
    run(&mirador, &["w1", "h1"], &tag, cx);
    let left = ["STARRED", "later", "urgent"];
    assert_eq!(there(&servers[0], "w1"), left);
    assert_eq!(there(&servers[1], "h1"), left);
    let both = [("h1".to_string(), true), ("w1".to_string(), true)];
    assert_eq!(snoozed(&mirador, cx), both);
    undo(&mirador, cx);
    assert!(snoozed(&mirador, cx).is_empty());
    let back = ["INBOX", "STARRED", "later"];
    assert_eq!(there(&servers[0], "w1"), back);
    assert_eq!(there(&servers[1], "h1"), back);

    let file = QuickAction {
        then: Then::Move("GitHub".into()),
        ..reminding(Remind::TomorrowMorning)
    };
    run(&mirador, &["w1"], &file, cx);
    assert_eq!(there(&servers[0], "w1"), ["STARRED", "github", "later"]);
    assert_eq!(snoozed(&mirador, cx), [("w1".to_string(), false)]);
    undo(&mirador, cx);
    assert!(snoozed(&mirador, cx).is_empty());
    assert_eq!(there(&servers[0], "w1"), back);
}

#[test]
fn a_reminder_set_anew_in_snoozed_is_undone_to_the_one_before() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    run(&mirador, &["w1"], &reminding(Remind::TomorrowMorning), cx);
    show(&mirador, View::Snoozed, cx);
    let until = |cx: &mut gpui::VisualTestContext| {
        mirador.read_with(cx, |n, _| {
            n.snoozed.iter().map(|s| s.until_ms).collect::<Vec<_>>()
        })
    };
    let first = until(cx);
    // Another time: it stays listed. A reminder: it goes to Reminders.
    run(&mirador, &["w1"], &reminding(Remind::NextWeek), cx);
    assert!(here(&mirador, "w1", cx).1);
    undo(&mirador, cx);
    assert_eq!(until(cx), first);
    run(&mirador, &["w1"], &reminding(Remind::NoReplyInAWeek), cx);
    assert_eq!(snoozed(&mirador, cx), [("w1".to_string(), true)]);
    assert!(mirador.read_with(cx, |n, _| n.visible().is_empty()));
    undo(&mirador, cx);
    assert_eq!(until(cx), first);
    assert_eq!(snoozed(&mirador, cx), [("w1".to_string(), false)]);
    assert!(here(&mirador, "w1", cx).1);
}

#[test]
fn an_account_never_opened_is_left_and_said_so() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::ALL_INBOXES, cx);
    run(&mirador, &["h1"], &github(), cx);
    assert_eq!(
        notice(&mirador, cx),
        "1 left as it was: the folders of me@home.example are not known yet, open it once."
    );
    // Without a folder or a tag in it, nothing has to be known.
    let done = QuickAction {
        then: Then::Archive,
        ..action("Done")
    };
    run(&mirador, &["h1"], &done, cx);
    assert_eq!(there(&servers[1], "h1"), ["STARRED", "later"]);
}

/// Opens the toolbar's quick actions menu and picks from it with the arrow keys and Return.
fn pick_from_menu(mirador: &Entity<Mirador>, row: usize, cx: &mut gpui::VisualTestContext) {
    cx.update(|window, cx| mirador.update(cx, |n, cx| n.toggle_menu(Menu::Quick, window, cx)));
    cx.run_until_parked();
    let menu: gpui::AnyWindowHandle = mirador
        .read_with(cx, |n, _| {
            (n.menu_window.map(Into::into)).or(n.menu_inline.as_ref().map(|m| m.2))
        })
        .expect("the menu opens");
    let keys = format!("{}enter", "down ".repeat(row + 1));
    cx.cx.simulate_keystrokes(menu, &keys);
    cx.run_until_parked();
}

#[test]
fn the_toolbars_menu_runs_the_one_picked_on_every_picked_conversation() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, ids, mirador, cx) = both_connected(&mut app, &servers);
    both_listed(&mirador, &ids, cx);
    let star = QuickAction {
        star: Some(true),
        ..action("Star")
    };
    let tag = QuickAction {
        id: "quick-2".into(),
        add_tags: vec!["Urgent".into()],
        ..action("Urgent")
    };
    crate::quick_actions::set_current(vec![star, tag]);
    mirador.update(cx, |n, _| {
        let rows = ["w0", "h0"].map(|id| row(n, id));
        n.selected = rows[0];
        n.reader_idle = false;
        n.picked = rows.into_iter().collect();
    });
    pick_from_menu(&mirador, 1, cx);
    for (server, id) in [(&servers[0], "w0"), (&servers[1], "h0")] {
        let labels = there(server, id);
        assert!(labels.contains(&"urgent".to_string()), "{id}: {labels:?}");
        assert!(!labels.contains(&"STARRED".to_string()), "{id}: {labels:?}");
    }
    // After them, the way to change them.
    assert!(mirador.read_with(cx, |n, _| n.settings_window.is_none()));
    pick_from_menu(&mirador, 2, cx);
    assert!(mirador.read_with(cx, |n, _| n.settings_window.is_some()));
}

#[test]
fn the_toolbars_button_is_there_once_there_is_a_quick_action() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    let button = |cx: &mut gpui::VisualTestContext| {
        super::a11y_tests::redraw(cx);
        let tree = super::a11y_tests::A11yTree::of(cx);
        let toolbar = tree.expect("Toolbar", &t!("actions-menu-conversation-a11y"));
        let name = t!("settings-quick-actions");
        tree.descendants(&toolbar)
            .iter()
            .any(|n| n.role() == "Button" && n.label() == Some(name.as_ref()))
    };
    super::a11y_tests::screen_reader_on(cx);
    mirador.update(cx, |n, cx| {
        n.selected = row(n, "w0");
        n.reader_idle = false;
        cx.notify();
    });
    crate::quick_actions::set_current(Vec::new());
    assert!(!button(cx));
    crate::quick_actions::set_current(vec![action("Star")]);
    assert!(button(cx));
    // Not where they do nothing.
    mirador.read_with(cx, |n, _| assert!(n.quick_button()));
    show(&mirador, View::Trash, cx);
    mirador.read_with(cx, |n, _| assert!(!n.quick_button()));
    crate::quick_actions::set_current(Vec::new());
}

fn to_github() -> QuickAction {
    QuickAction {
        then: Then::Move("GitHub".into()),
        ..action("File")
    }
}

/// The star is on already when the server refuses to archive: it comes off again, and the
/// conversations it did archive keep theirs.
#[test]
fn a_star_that_went_through_comes_off_when_the_archive_is_refused() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let steps = QuickAction {
        star: Some(true),
        read: Some(true),
        then: Then::Archive,
        ..reminding(Remind::TomorrowMorning)
    };
    crate::quick_actions::set_current(vec![steps.clone()]);
    mirador.update(cx, |n, cx| {
        let rows = ["w0", "w2"].map(|id| row(n, id));
        n.selected = rows[0];
        n.reader_idle = false;
        n.picked = rows.into_iter().collect();
        n.run_quick_action(&steps.id, cx);
    });
    let starred = |id: &str| there(&servers[0], id).contains(&"STARRED".to_string());
    while !starred("w0") {
        assert!(cx.executor().tick(), "the star goes out");
    }
    assert!(there(&servers[0], "w0").contains(&"INBOX".to_string()));
    servers[0].refused_threads.lock().unwrap().push("w0".into());
    while cx.executor().tick() {
        let asked = servers[0].asked();
        if asked.contains(&("w2".to_string(), "Archive".to_string())) {
            break;
        }
    }
    servers[0].refused_threads.lock().unwrap().clear();
    cx.run_until_parked();
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    let (labels, listed) = here(&mirador, "w0", cx);
    assert!(listed, "back in the list");
    assert_eq!(labels, ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w2"), ["STARRED", "todo"]);
    let still: Vec<String> = snoozed(&mirador, cx)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(still, ["w2"]);
    // Undo is for the other one.
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w2"), ["INBOX", "UNREAD", "todo"]);
}

#[test]
fn a_refused_archive_takes_it_out_of_the_folder_too() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    // Leaving the inbox is refused, the folder is not.
    servers[0].refused_threads.lock().unwrap().push("w0".into());
    run(&mirador, &["w0", "w2"], &to_github(), cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert!(here(&mirador, "w0", cx).1, "back in the list");
    servers[0].refused_threads.lock().unwrap().clear();
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w2"), ["INBOX", "UNREAD", "todo"]);
    for id in ["w0", "w2"] {
        assert_eq!(here(&mirador, id, cx).0, there(&servers[0], id));
    }
}

#[test]
fn each_undo_takes_back_the_whole_action_before() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let before: Vec<_> = ["w0", "w1", "w2"].map(|id| there(&servers[0], id)).into();
    run(&mirador, &["w0"], &github(), cx);
    run(&mirador, &["w2"], &github(), cx);
    // And Done on its own after them.
    mirador.update(cx, |n, cx| {
        n.selected = row(n, "w1");
        n.remove_selected(mail::Change::Archive, cx);
    });
    cx.run_until_parked();
    assert_eq!(there(&servers[0], "w1"), ["STARRED", "later"]);
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w1"), before[1]);
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w2"), before[2]);
    let done = ["STARRED", "github", "todo", "urgent"];
    assert_eq!(there(&servers[0], "w0"), done);
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w0"), before[0]);
    mirador.read_with(cx, |n, _| {
        assert!(!n.can_undo() && n.quick_behind.is_empty());
    });
}

/// What an earlier move put in the folder (`moved_part`) is not what this action did.
#[test]
fn undo_takes_off_the_folder_whatever_an_earlier_move_put_there() {
    let servers = servers();
    let work = &servers[0];
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    mirador.update(cx, |n, _| {
        let key = n.undo_key(row(n, "w0")).expect("its key");
        n.moved_part.insert(key, Some(Vec::new()));
    });
    run(&mirador, &["w0"], &to_github(), cx);
    assert!(work.labels_of("w0").contains(&"github".to_string()));
    undo(&mirador, cx);
    let labels = work.labels_of("w0");
    assert!(!labels.contains(&"github".to_string()), "{labels:?}");
    assert!(labels.contains(&"INBOX".to_string()), "{labels:?}");
}

#[test]
fn cancelled_before_it_went_out_nothing_of_it_is_left() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let file = QuickAction {
        remind: Some(Remind::TomorrowMorning),
        ..github()
    };
    crate::quick_actions::set_current(vec![file]);
    mirador.update(cx, |n, cx| {
        let rows = ["w0", "w2"].map(|id| row(n, id));
        n.selected = rows[0];
        n.reader_idle = false;
        n.picked = rows.into_iter().collect();
        n.run_quick_action("quick-1", cx);
        let job = n.jobs.first().expect("in the queue");
        assert!(n.jobs.cancel(job));
    });
    cx.run_until_parked();
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w2"), ["INBOX", "UNREAD", "todo"]);
    assert!(snoozed(&mirador, cx).is_empty());
    for id in ["w0", "w2"] {
        let (labels, listed) = here(&mirador, id, cx);
        assert!(listed, "{id} is back in the list");
        assert_eq!(labels, there(&servers[0], id));
    }
}

#[test]
fn one_whose_folder_is_refused_stays_in_the_inbox() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    // The server does not know it any more, so it refuses the folder.
    servers[0].threads.lock().unwrap().retain(|t| t.id != "w0");
    run(&mirador, &["w0", "w2"], &to_github(), cx);
    let asked = servers[0].asked();
    let archived: Vec<&str> = (asked.iter())
        .filter(|(_, what)| what == "Archive")
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(archived, ["w2"]);
    let (labels, listed) = here(&mirador, "w0", cx);
    assert!(listed, "back in the list");
    assert_eq!(labels, ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w2"), ["UNREAD", "github", "todo"]);
    mirador.read_with(cx, |n, _| assert!(n.unfiled.is_empty()));
}

#[test]
fn a_deleted_one_found_elsewhere_is_left_as_it_is() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    // As a search lists them; an answer being written makes no draft of a conversation.
    for (id, label) in [("w0", "TRASH"), ("w1", "SPAM"), ("w2", "DRAFT")] {
        mirador.update(cx, |n, _| {
            let row = row(n, id);
            n.mails[row].labels.push(label.into());
            if id != "w2" {
                n.mails[row].labels.retain(|l| l != "INBOX");
            }
        });
    }
    let tag = QuickAction {
        add_tags: vec!["Urgent".into()],
        ..action("Urgent")
    };
    run(&mirador, &["w0", "w1", "w2"], &tag, cx);
    let changed: Vec<String> = servers[0].asked().into_iter().map(|(id, _)| id).collect();
    assert_eq!(changed, ["w2"]);
    assert_eq!(
        notice(&mirador, cx),
        "2 left as they were: in Drafts, Spam or Trash."
    );
}

#[test]
fn with_conversations_off_only_the_reminder_is_for_the_whole_conversation() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    for (n, id) in ["a", "b", "c"].into_iter().enumerate() {
        servers[0].add_message("t", id, &["INBOX"], now + n as i64);
    }
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    mirador.update(cx, |n, cx| n.set_conversations(false, cx));
    cx.run_until_parked();
    let one = mail::message_row_id("t", "b");
    let tag = QuickAction {
        add_tags: vec!["Urgent".into()],
        ..reminding(Remind::TomorrowMorning)
    };
    run(&mirador, &[&one], &tag, cx);
    assert_eq!(snoozed(&mirador, cx), [("t".to_string(), false)]);
    for message in servers[0].messages_of("t") {
        let has = |label: &str| message.labels.iter().any(|l| l == label);
        assert_eq!(has("urgent"), message.id == one, "{}", message.id);
        assert!(!has("INBOX"), "{}", message.id);
    }
    undo(&mirador, cx);
    assert!(snoozed(&mirador, cx).is_empty());
    for message in servers[0].messages_of("t") {
        assert_eq!(message.labels, ["INBOX"], "{}", message.id);
    }
}

#[test]
fn offline_the_steps_follow_a_change_that_waits_already_in_order() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    servers[0].offline.store(true, Ordering::SeqCst);
    let star = QuickAction {
        star: Some(true),
        ..action("Star")
    };
    run(&mirador, &["w0"], &star, cx);
    let file = QuickAction {
        star: None,
        ..github()
    };
    run(&mirador, &["w0"], &file, cx);
    let kinds = |id: &str, cx: &mut gpui::VisualTestContext| -> Vec<String> {
        mirador.read_with(cx, |n, _| {
            let of = n.outbox.changes.iter().filter(|(queued, _)| queued == id);
            of.map(|(_, action)| format!("{action:?}")).collect()
        })
    };
    let waiting = kinds("w0", cx);
    let at = |what: &str| {
        let found = waiting.iter().position(|kind| kind.contains(what));
        found.unwrap_or_else(|| panic!("no {what} in {waiting:?}"))
    };
    assert!(at("Star") < at("MarkRead"), "{waiting:?}");
    assert!(at("MarkRead") < at("urgent"), "{waiting:?}");
    assert!(at("urgent") < at("github"), "{waiting:?}");
    assert!(at("github") < at("Archive"), "{waiting:?}");
}

#[test]
fn of_two_folders_shown_alike_the_one_by_that_whole_name_is_taken() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let mut labels = servers[0].labels.lock().unwrap();
    labels.insert(0, mail::Label::new("nested", "INBOX/GitHub"));
    drop(labels);
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    run(&mirador, &["w0"], &to_github(), cx);
    assert_eq!(there(&servers[0], "w0"), ["UNREAD", "github"]);
}

#[test]
fn the_key_of_a_space_is_not_free_for_a_quick_action() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx, work, _) = spaces_tests::launched_in_spaces(&mut app);
    let key = spaces::space_keys()[0];
    let taken = |key: &str| {
        let now = crate::shortcuts::current();
        crate::shortcuts::taken_in_mail(&now, key, &crate::fixed_in_mail())
    };
    assert!(matches!(taken(key), crate::shortcuts::Taken::Fixed(_)));
    mirador.update(cx, |n, cx| n.delete_space(&work, cx));
    cx.run_until_parked();
    assert!(matches!(taken(key), crate::shortcuts::Taken::Free));
}

/// Picks these, runs the action and cancels it before anything went out.
fn run_and_cancel(
    mirador: &Entity<Mirador>,
    on: &[&str],
    action: &QuickAction,
    cx: &mut gpui::VisualTestContext,
) {
    crate::quick_actions::set_current(vec![action.clone()]);
    mirador.update(cx, |n, cx| {
        n.picked = on.iter().map(|id| row(n, id)).collect();
        n.selected = row(n, on[0]);
        n.reader_idle = false;
        n.run_quick_action(&action.id, cx);
        let job = n.jobs.first().expect("in the queue");
        assert!(n.jobs.cancel(job));
    });
    cx.run_until_parked();
}

#[test]
fn cancelled_without_leaving_the_inbox_nothing_of_it_is_left_either() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    for id in ["s0", "s1"] {
        servers[0].add(Fake::thread(id, &["STARRED", "UNREAD"], now));
    }
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let tag = QuickAction {
        read: Some(true),
        add_tags: vec!["Urgent".into()],
        ..action("Tag")
    };
    run_and_cancel(&mirador, &["w0", "w2"], &tag, cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w2"), ["INBOX", "UNREAD", "todo"]);
    // In Starred a move leaves nothing: the folder is its last step.
    show(&mirador, View::Starred, cx);
    let file = QuickAction {
        read: Some(true),
        ..to_github()
    };
    run_and_cancel(&mirador, &["s0", "s1"], &file, cx);
    for id in ["s0", "s1"] {
        assert_eq!(there(&servers[0], id), ["STARRED", "UNREAD"]);
        assert_eq!(here(&mirador, id, cx).0, there(&servers[0], id));
    }
}

#[test]
fn retry_does_no_more_than_remind_of_those_that_went_along() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    for (n, id) in ["a", "b"].into_iter().enumerate() {
        servers[0].add_message("t", id, &["INBOX"], now + n as i64);
    }
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    mirador.update(cx, |n, cx| n.set_conversations(false, cx));
    cx.run_until_parked();
    let (a, b) = (
        mail::message_row_id("t", "a"),
        mail::message_row_id("t", "b"),
    );
    let tag = QuickAction {
        add_tags: vec!["Urgent".into()],
        ..reminding(Remind::TomorrowMorning)
    };
    servers[0].refused_threads.lock().unwrap().push(b.clone());
    run(&mirador, &[&a], &tag, cx);
    servers[0].refused_threads.lock().unwrap().clear();
    mirador.update(cx, |n, cx| {
        let rows = queue::Rows::of(&n.jobs, false, Vec::new(), n.history_groups.len());
        let press = rows.now[0].press.clone().expect("Retry");
        assert!(matches!(press, queue::Press::Retry(_)));
        n.queue_press(press, cx);
    });
    cx.run_until_parked();
    let of = |id: &str| {
        let all = servers[0].messages_of("t");
        let found = all.into_iter().find(|m| m.id == id);
        found.expect("listed").labels
    };
    assert_eq!(of(&a), ["urgent"]);
    assert!(of(&b).is_empty(), "{:?}", of(&b));
}

#[test]
fn a_filed_conversation_with_a_deleted_message_is_not_in_the_trash() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let now = chrono::Utc::now().timestamp_millis();
    servers[0].add(Fake::thread("filed", &["STARRED", "github"], now));
    let (_one, ids, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Starred, cx);
    // As a search lists it, one of its messages deleted.
    mirador.update(cx, |n, _| {
        let row = row(n, "filed");
        n.mails[row].labels.push("TRASH".into());
    });
    let gmail = mirador.read_with(cx, |n, _| n.kind_of(&ids[0]) == Some(AccountKind::Gmail));
    let tag = QuickAction {
        add_tags: vec!["Urgent".into()],
        ..action("Urgent")
    };
    run(&mirador, &["filed"], &tag, cx);
    let tagged = there(&servers[0], "filed").contains(&"urgent".to_string());
    // On Gmail the deleted message has the label as well: nothing says there is another.
    assert_eq!(tagged, !gmail);
}

/// `servers`, with the same email in both inboxes, shown as one row in All inboxes.
fn combined(
    app: &mut gpui::TestAppContext,
) -> (
    [Arc<Fake>; 2],
    super::app_tests::OneApp,
    Entity<Mirador>,
    &mut gpui::VisualTestContext,
) {
    let servers = servers();
    for fake in &servers {
        let now = chrono::Utc::now().timestamp_millis();
        let mut mail = Fake::thread("both", &["INBOX", "UNREAD"], now);
        mail.sender_address = "ana@example.com".into();
        mail.message_ids = vec!["<both@example.com>".into()];
        fake.add(mail);
    }
    let (one, ids, mirador, cx) = both_connected(app, &servers);
    both_listed(&mirador, &ids, cx);
    mirador.update(cx, |n, cx| n.set_deduplicate_mail(true, cx));
    cx.run_until_parked();
    mirador.read_with(cx, |n, _| {
        let mail = &n.mails[row(n, "both")];
        assert_eq!(n.account_of(mail), ids[0]);
        assert_eq!(mail.duplicates.len(), 1);
    });
    (servers, one, mirador, cx)
}

/// How often `fake` was asked to make `change`.
fn times(fake: &Fake, change: &str) -> usize {
    fake.asked().iter().filter(|(_, c)| c == change).count()
}

/// Combine duplicate emails: the row stands for both accounts' copies, so read, star and
/// Done reach both, though only one account has a row; one Undo takes all of it back.
#[test]
fn a_combined_row_is_changed_in_every_account() {
    let mut app = gpui::TestAppContext::single();
    let (servers, _one, mirador, cx) = combined(&mut app);
    let done = QuickAction {
        read: Some(true),
        star: Some(true),
        then: Then::Archive,
        ..action("Done")
    };
    run(&mirador, &["both"], &done, cx);
    for fake in &servers {
        assert_eq!(there(fake, "both"), ["STARRED"]);
    }
    undo(&mirador, cx);
    for fake in &servers {
        assert_eq!(there(fake, "both"), ["INBOX", "UNREAD"]);
    }
}

/// The email shown stays in its inbox, as its folder or leaving is refused: so do the copies.
#[test]
fn a_combined_row_that_stays_keeps_every_copy_in_its_inbox() {
    for folder in [true, false] {
        let mut app = gpui::TestAppContext::single();
        let (servers, _one, mirador, cx) = combined(&mut app);
        if folder {
            // The server does not know it any more, so it refuses the folder.
            servers[0]
                .threads
                .lock()
                .unwrap()
                .retain(|t| t.id != "both");
        } else {
            servers[0]
                .refused_threads
                .lock()
                .unwrap()
                .push("both".into());
        }
        run(&mirador, &["both"], &to_github(), cx);
        assert!(here(&mirador, "both", cx).1, "back in the list");
        assert_eq!(there(&servers[1], "both"), ["INBOX", "UNREAD"], "{folder}");
        mirador.read_with(cx, |n, _| assert!(n.removed_duplicates.is_empty()));
    }
}

/// Cancelled before anything went out: no copy leaves its inbox, nor is sent back to it.
#[test]
fn a_combined_row_cancelled_leaves_the_copies_alone() {
    let mut app = gpui::TestAppContext::single();
    let (servers, _one, mirador, cx) = combined(&mut app);
    run_and_cancel(&mirador, &["both"], &to_github(), cx);
    for fake in &servers {
        assert_eq!(there(fake, "both"), ["INBOX", "UNREAD"]);
        assert_eq!((times(fake, "Archive"), times(fake, "Unarchive")), (0, 0));
    }
    mirador.read_with(cx, |n, _| assert!(n.removed_duplicates.is_empty()));
}

/// The sample mail has no ids: its rows are known by their subjects.
#[test]
fn undo_brings_back_the_sample_mail_as_it_was() {
    let mut app = gpui::TestAppContext::single();
    let (_one, mirador, cx) = super::app_tests::open(&mut app);
    let shown = |n: &Mirador| {
        let rows = n.visible();
        let row = |i: &usize| {
            let m = &n.mails[*i];
            (m.subject.clone(), m.unread, m.starred, m.labels.clone())
        };
        rows.iter().map(row).collect::<Vec<_>>()
    };
    let before = mirador.read_with(cx, |n, _| shown(n));
    let later = Some(Remind::TomorrowMorning);
    for (then, remind) in [
        (Then::Archive, None),
        (Then::Stay, None),
        (Then::Stay, later),
    ] {
        let steps = QuickAction {
            star: Some(true),
            read: Some(true),
            then,
            remind,
            ..action("Read later")
        };
        mirador.update(cx, |n, cx| {
            n.picked = n.visible().into_iter().take(3).collect();
            n.reader_idle = false;
            crate::quick_actions::set_current(vec![steps.clone()]);
            n.run_quick_action(&steps.id, cx);
        });
        cx.run_until_parked();
        assert_ne!(mirador.read_with(cx, |n, _| shown(n)), before);
        undo(&mirador, cx);
        assert_eq!(mirador.read_with(cx, |n, _| shown(n)), before);
    }
    run_missing_folder(&mirador, cx);
    let notice = mirador
        .read_with(cx, |n, _| n.notice.clone())
        .expect("said");
    assert!(
        notice.contains(": luan@example.com has no folder"),
        "{notice}"
    );
}

fn run_missing_folder(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) {
    let nowhere = QuickAction {
        then: Then::Move("Nowhere".into()),
        ..action("File")
    };
    crate::quick_actions::set_current(vec![nowhere.clone()]);
    mirador.update(cx, |n, cx| n.run_quick_action(&nowhere.id, cx));
    cx.run_until_parked();
}

/// Undo is of the list it was made in: a search has other rows, so it has nothing to take
/// back (and never half of it, the reminder without the inbox).
#[test]
fn a_search_ends_undo_whole() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let later = QuickAction {
        star: Some(true),
        ..reminding(Remind::TomorrowMorning)
    };
    run(&mirador, &["w0"], &later, cx);
    let done = there(&servers[0], "w0");
    mirador.update(cx, |n, cx| {
        n.search
            .update(cx, |input, cx| input.set("w1".into(), usize::MAX, cx));
        n.run_search(cx);
        assert!(!n.can_undo());
        n.undo(cx);
    });
    cx.run_until_parked();
    assert_eq!(there(&servers[0], "w0"), done);
    assert_eq!(snoozed(&mirador, cx), [("w0".to_string(), false)]);
}

/// The list was read anew and has no row for it any more: Undo still takes back all of it.
#[test]
fn undo_brings_back_one_no_longer_listed() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let file = QuickAction {
        remind: Some(Remind::TomorrowMorning),
        ..github()
    };
    run(&mirador, &["w0"], &file, cx);
    mirador.update(cx, |n, _| {
        let row = row(n, "w0");
        n.mails.remove(row);
        n.done.remove(row);
        n.history.clear();
        n.history_groups.clear();
        n.selected = 0;
    });
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert!(snoozed(&mirador, cx).is_empty());
}

/// Undo pressed while the action is still being sent goes out after it, wherever it was run.
#[test]
fn undo_never_overtakes_the_action() {
    for view in [View::Starred, View::Inbox] {
        for ticks in 0..14 {
            let mut app = gpui::TestAppContext::single();
            let servers = servers();
            let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
            show(&mirador, view, cx);
            crate::quick_actions::set_current(vec![github()]);
            mirador.update(cx, |n, cx| {
                n.selected = row(n, "w1");
                n.reader_idle = false;
                n.run_quick_action("quick-1", cx);
            });
            for _ in 0..ticks {
                cx.executor().tick();
            }
            undo(&mirador, cx);
            let before = ["INBOX", "STARRED", "later"];
            assert_eq!(there(&servers[0], "w1"), before, "{view:?}, {ticks}");
            assert_eq!(here(&mirador, "w1", cx).0, before, "{view:?}, {ticks}");
        }
    }
}

#[test]
fn undone_offline_nothing_of_it_is_left_once_connected() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    servers[0].offline.store(true, Ordering::SeqCst);
    run(&mirador, &["w0", "w1"], &github(), cx);
    undo(&mirador, cx);
    servers[0].offline.store(false, Ordering::SeqCst);
    for _ in 0..60 {
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
    }
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert_eq!(there(&servers[0], "w1"), ["INBOX", "STARRED", "later"]);
}

/// Another mailbox is open by the time the server refuses it: it is taken back all the same.
#[test]
fn refused_after_another_mailbox_was_opened_it_is_taken_back() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    let steps = QuickAction {
        add_tags: vec!["Urgent".into()],
        then: Then::Archive,
        ..reminding(Remind::TomorrowMorning)
    };
    crate::quick_actions::set_current(vec![steps]);
    servers[0].refused_threads.lock().unwrap().push("w0".into());
    mirador.update(cx, |n, cx| {
        n.selected = row(n, "w0");
        n.reader_idle = false;
        n.run_quick_action("quick-1", cx);
        // As the other mailbox does once it is on screen.
        n.forget_undo();
        assert!(!n.can_undo());
        n.select_mailbox(View::Snoozed, cx);
    });
    cx.run_until_parked();
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert!(snoozed(&mirador, cx).is_empty());
}

#[test]
fn a_folder_refused_outside_the_inbox_takes_back_the_other_steps() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Starred, cx);
    // The server does not know it any more, so it refuses the folder.
    servers[0].threads.lock().unwrap().retain(|t| t.id != "w3");
    let file = QuickAction {
        remind: Some(Remind::TomorrowMorning),
        ..to_github()
    };
    run(&mirador, &["w3"], &file, cx);
    assert!(snoozed(&mirador, cx).is_empty());
    let (labels, listed) = here(&mirador, "w3", cx);
    assert!(listed);
    assert_eq!(labels, ["STARRED", "UNREAD"]);
    mirador.read_with(cx, |n, _| assert!(!n.can_undo()));
}

/// Read in one account and not in the other: only the copy the action marked is unread again.
#[test]
fn undo_leaves_the_copies_the_action_did_not_change() {
    let mut app = gpui::TestAppContext::single();
    let (servers, _one, mirador, cx) = combined(&mut app);
    // The shown account's copy was read and the other's starred before.
    for (at, change) in [
        (None, mail::Change::MarkRead),
        (Some(0), mail::Change::Star),
    ] {
        mirador.update(cx, |n, _| {
            let row = row(n, "both");
            n.mails[row].flag_copy(at, change);
        });
    }
    let set = |server: usize, edit: fn(&mut Vec<String>)| {
        let mut threads = servers[server].threads.lock().unwrap();
        let thread = threads.iter_mut().find(|t| t.id == "both").expect("there");
        edit(&mut thread.labels);
    };
    set(0, |labels| labels.retain(|l| l != "UNREAD"));
    set(1, |labels| labels.push("STARRED".into()));
    let mark = QuickAction {
        read: Some(true),
        star: Some(true),
        ..action("Mark")
    };
    run(&mirador, &["both"], &mark, cx);
    for fake in &servers {
        assert_eq!(there(fake, "both"), ["INBOX", "STARRED"]);
    }
    undo(&mirador, cx);
    assert_eq!(there(&servers[0], "both"), ["INBOX"]);
    assert_eq!(there(&servers[1], "both"), ["INBOX", "STARRED", "UNREAD"]);
    mirador.read_with(cx, |n, _| {
        let mail = &n.mails[row(n, "both")];
        assert!(mail.unread && mail.starred);
        assert!(!mail.raw_unread() && !mail.raw_starred());
    });
}

#[test]
fn retry_from_another_mailbox_keeps_the_failed_action() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    show(&mirador, View::Inbox, cx);
    servers[0].refused_threads.lock().unwrap().push("w0".into());
    run(&mirador, &["w0", "w2"], &github(), cx);
    servers[0].refused_threads.lock().unwrap().clear();
    let retry = |cx: &mut gpui::VisualTestContext| {
        mirador.update(cx, |n, cx| {
            let rows = queue::Rows::of(&n.jobs, false, Vec::new(), n.history_groups.len());
            let press = rows.now[0].press.clone().expect("Retry");
            assert!(matches!(press, queue::Press::Retry(_)));
            n.queue_press(press, cx);
        });
        cx.run_until_parked();
    };
    show(&mirador, View::Snoozed, cx);
    retry(cx);
    assert_eq!(there(&servers[0], "w0"), ["INBOX", "UNREAD"]);
    assert_eq!(
        notice(&mirador, cx),
        t!("actions-not-in-mailbox").to_string()
    );
    show(&mirador, View::Inbox, cx);
    retry(cx);
    let done = ["STARRED", "github", "todo", "urgent"];
    assert_eq!(there(&servers[0], "w0"), done);
}

/// On Gmail, where a folder is a label too.
#[test]
fn on_gmail_a_label_is_put_on_and_a_move_undone() {
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@gmail.example");
    let now = chrono::Utc::now().timestamp_millis();
    fake.labels.lock().unwrap().extend([
        mail::Label::new("github", "GitHub"),
        mail::Label::new("bills", "Bills"),
    ]);
    fake.add(Fake::thread("g0", &["INBOX", "UNREAD"], now));
    fake.add(Fake::thread("filed", &["STARRED", "github"], now - 60_000));
    let (_one, mirador, cx) = super::app_tests::signed_in(&mut app, fake.clone());
    mirador.read_with(cx, |n, _| {
        assert_eq!(n.kind_of(&n.account_id), Some(AccountKind::Gmail));
    });
    show(&mirador, View::Inbox, cx);
    let file = QuickAction {
        read: Some(true),
        add_tags: vec!["Bills".into()],
        ..to_github()
    };
    run(&mirador, &["g0"], &file, cx);
    assert_eq!(there(&fake, "g0"), ["bills", "github"]);
    undo(&mirador, cx);
    assert_eq!(there(&fake, "g0"), ["INBOX", "UNREAD"]);
    // A deleted message keeps its labels there: nothing says another one is left.
    show(&mirador, View::Starred, cx);
    mirador.update(cx, |n, _| {
        let row = row(n, "filed");
        n.mails[row].labels.push("TRASH".into());
    });
    run(&mirador, &["filed"], &file, cx);
    assert_eq!(there(&fake, "filed"), ["STARRED", "github"]);
}

/// An imported backup's quick actions are there at once, with their keys.
#[test]
fn an_imported_backup_brings_its_quick_actions() {
    let mut app = gpui::TestAppContext::single();
    let servers = servers();
    let (_one, _, mirador, cx) = both_connected(&mut app, &servers);
    let star = QuickAction {
        key: Some("ctrl-alt-9".into()),
        star: Some(true),
        ..action("Star")
    };
    crate::quick_actions::set_current(vec![star.clone()]);
    let bytes = mirador.read_with(cx, |n, _| n.backup_file(&HashMap::new()).expect("exported"));
    let file = mirador_core::backup::Backup::read(&bytes).expect("a backup");
    crate::quick_actions::set_current(vec![action("Here before")]);
    mirador.update(cx, |n, cx| n.import_backup(&file, cx));
    cx.run_until_parked();
    assert_eq!(crate::quick_actions::current(), [star]);
    crate::quick_actions::set_current(Vec::new());
}
