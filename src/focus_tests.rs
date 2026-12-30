//! Focused and Other in the window: which mail each tab has, where Inbox goes, what the
//! switch in Settings does to what is on screen, and a sender put in one of them for good
//! (in GPUI's test app, with servers in memory, as `app_tests`).

use super::super::a11y_tests::{A11yTree, press, redraw, screen_reader_on};
use super::super::app_tests::{launched_after, launched_with, rows, wait};
use super::super::menus::RowAction;
use super::*;
use mirador_core::sorting::{Category, Kind, Strength};
use mirador_core::testing::Fake;
use std::sync::atomic::Ordering;

const FOCUSED: View = View::Priority;
const ALL_FOCUSED: View = View::every(View::Priority);
const ALL_OTHER: View = View::every(View::Other);

/// An inbox with one of each: written by a person, an alert, a newsletter, a mailing list
/// and one in no category, newest first, the person's and the newsletter unread.
fn mixed(email: &str, name: &str) -> Arc<Fake> {
    let fake = Fake::new(email);
    let now = chrono::Utc::now().timestamp_millis();
    let each: [(&str, &[&str]); 5] = [
        ("person", &["INBOX", "UNREAD", "CATEGORY_PERSONAL"]),
        ("alert", &["INBOX", "CATEGORY_UPDATES"]),
        ("news", &["INBOX", "UNREAD", "CATEGORY_PROMOTIONS"]),
        ("list", &["INBOX", "CATEGORY_FORUMS"]),
        ("plain", &["INBOX"]),
    ];
    for (i, (kind, labels)) in each.into_iter().enumerate() {
        let id = format!("{name}{kind}");
        let mut row = Fake::thread(&id, labels, now - (i as i64 + 1) * 60_000);
        let from = mail::Person {
            name: format!("The {kind}"),
            address: format!("{kind}@{name}senders.example"),
        };
        row.senders = vec![from.address.clone()];
        row.people = vec![mail::Met {
            from,
            ..Default::default()
        }];
        fake.add(row);
    }
    fake
}

fn on(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) -> View {
    mirador.read_with(cx, |n, _| n.mailbox)
}

fn go(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, view: View) {
    mirador.update(cx, |n, cx| n.select_mailbox(view, cx));
    cx.run_until_parked();
}

fn switch(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, on: bool) {
    mirador.update(cx, |n, cx| n.set_focused_inbox(on, cx));
    cx.run_until_parked();
}

/// Runs what is ready to run until `there`. A loading screen or line moves for as long as it
/// shows, so waiting for everything to come to rest (`run_until_parked`) never ends.
fn until(
    mirador: &Entity<Mirador>,
    cx: &mut gpui::VisualTestContext,
    there: impl Fn(&Mirador) -> bool,
) {
    let start = std::time::Instant::now();
    let executor = cx.executor();
    while !mirador.read_with(cx, |n, _| there(n)) {
        assert!(start.elapsed() < Duration::from_secs(20), "never there");
        executor.tick();
    }
}

/// The switch was turned on in an earlier run.
fn switched_on() {
    let mut settings = crate::settings::load();
    settings.set_focused_inbox(true);
    crate::settings::save(&settings).expect("the tests' settings");
    crate::settings::flush();
}

#[test]
fn the_switch_divides_the_inbox_on_screen_and_joins_it_again() {
    let fake = mixed("me@example.com", "");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    let whole = ["person*", "alert", "news*", "list", "plain"];
    assert_eq!(rows(&mirador, cx), whole);
    assert!(!mirador.read_with(cx, |n, _| n.focus_tabs()));

    switch(&mirador, cx, true);
    assert_eq!(on(&mirador, cx), FOCUSED);
    // What is in no category is in Focused: nothing is in neither tab.
    assert_eq!(rows(&mirador, cx), ["person*", "alert", "plain"]);
    assert!(fake.sorts.load(std::sync::atomic::Ordering::SeqCst));
    mirador.update(cx, |n, cx| n.show_focus_tab(View::Other, cx));
    cx.run_until_parked();
    assert_eq!(on(&mirador, cx), View::Other);
    assert_eq!(rows(&mirador, cx), ["news*", "list"]);

    // Inbox, from Other and from anywhere else, is Focused; both are Inbox in the sidebar.
    for from in [View::Other, View::Starred] {
        go(&mirador, cx, from);
        go(&mirador, cx, View::Inbox);
        assert_eq!(on(&mirador, cx), FOCUSED, "from {from:?}");
    }
    for tab in TABS {
        go(&mirador, cx, tab);
        mirador.read_with(cx, |n, _| {
            assert!(n.shows_mailbox(View::Inbox), "{tab:?}");
            let sidebar = n.sidebar_now().rows();
            assert!(sidebar.contains(&SidebarRow::Mailbox(View::Inbox)));
            assert!(!sidebar.contains(&SidebarRow::Mailbox(tab)));
        });
    }

    // From Other: the whole inbox again, nothing lost.
    switch(&mirador, cx, false);
    assert_eq!(on(&mirador, cx), View::Inbox);
    assert_eq!(rows(&mirador, cx), whole);
    assert!(!fake.sorts.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn a_mailbox_that_is_no_inbox_stays_open_through_the_switch() {
    let fake = mixed("me@example.com", "");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    go(&mirador, cx, View::Starred);
    for on_now in [true, false] {
        switch(&mirador, cx, on_now);
        assert_eq!(on(&mirador, cx), View::Starred);
    }
}

#[test]
fn all_inboxes_has_the_tabs_once_every_account_has() {
    let (work, home) = (
        mixed("me@work.example", "w-"),
        mixed("me@home.example", "h-"),
    );
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) = launched_with(&mut app, &[work, home]);
    wait(cx, Duration::from_secs(5));
    go(&mirador, cx, View::ALL_INBOXES);
    assert_eq!(on(&mirador, cx), View::ALL_INBOXES);
    assert_eq!(rows(&mirador, cx).len(), 10);

    switch(&mirador, cx, true);
    assert_eq!(on(&mirador, cx), ALL_FOCUSED);
    let mut listed = rows(&mirador, cx);
    listed.sort();
    let focused = [
        "h-alert",
        "h-person*",
        "h-plain",
        "w-alert",
        "w-person*",
        "w-plain",
    ];
    assert_eq!(listed, focused);
    mirador.read_with(cx, |n, _| {
        assert!(n.shows_mailbox(View::ALL_INBOXES));
        assert_eq!(n.focus_tab_unread(FOCUSED), 2);
        assert_eq!(n.focus_tab_unread(View::Other), 2);
        // The sidebar's number is the whole inbox's.
        assert_eq!(n.every_sum(View::ALL_INBOXES), Some((4, false)));
        assert!(n.all_inboxes_whole_in(ALL_FOCUSED));
    });
    go(&mirador, cx, ALL_OTHER);
    let mut listed = rows(&mirador, cx);
    listed.sort();
    assert_eq!(listed, ["h-list", "h-news*", "w-list", "w-news*"]);

    // An account opened by its row, and All inboxes again.
    mirador.update(cx, |n, cx| n.pick_account(ids[1].clone(), cx));
    wait(cx, Duration::from_secs(1));
    assert_eq!(on(&mirador, cx), FOCUSED);
    assert_eq!(rows(&mirador, cx), ["h-person*", "h-alert", "h-plain"]);
    go(&mirador, cx, View::ALL_INBOXES);
    assert_eq!(on(&mirador, cx), ALL_FOCUSED);

    // One account set apart: All inboxes is one list, with all of both accounts' mail.
    mirador.update(cx, |n, cx| {
        n.settings
            .inbox_categories
            .insert(ids[0].clone(), CategoryStyle::Off);
        n.inbox_categories_changed(&ids[..1], cx);
    });
    cx.run_until_parked();
    assert_eq!(on(&mirador, cx), View::ALL_INBOXES);
    assert_eq!(rows(&mirador, cx).len(), 10);
}

/// A settings backup with the switch on divides the inbox on screen at once, and one with it
/// off joins it again: both sort it from then on, or no longer.
#[test]
fn an_imported_backup_brings_the_switch() {
    let fake = mixed("me@example.com", "");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    let file = |mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext| {
        let bytes = mirador.read_with(cx, |n, _| n.backup_file(&HashMap::new()).expect("exported"));
        mirador_core::backup::Backup::read(&bytes).expect("a backup")
    };
    let off = file(&mirador, cx);
    switch(&mirador, cx, true);
    let halved = file(&mirador, cx);
    let sorts = || fake.sorts.load(std::sync::atomic::Ordering::SeqCst);

    mirador.update(cx, |n, cx| n.import_backup(&off, cx));
    cx.run_until_parked();
    assert_eq!(on(&mirador, cx), View::Inbox);
    assert_eq!(rows(&mirador, cx).len(), 5);
    assert!(!sorts());

    mirador.update(cx, |n, cx| n.import_backup(&halved, cx));
    cx.run_until_parked();
    assert_eq!(on(&mirador, cx), FOCUSED);
    assert_eq!(rows(&mirador, cx), ["person*", "alert", "plain"]);
    assert!(sorts());
}

#[test]
fn a_launch_opens_on_focused_wherever_the_inbox_was_left() {
    for left in [View::Inbox, View::Priority, View::Other] {
        let fake = mixed("me@example.com", "");
        let mut app = gpui::TestAppContext::single();
        let (_one, _, mirador, cx) = launched_after(&mut app, &[fake], |ids| {
            switched_on();
            let place = crate::place::Place::of(&ids[0], left, None).expect("a place");
            crate::place::save(place);
        });
        assert_eq!(on(&mirador, cx), FOCUSED, "left on {left:?}");
        assert_eq!(rows(&mirador, cx), ["person*", "alert", "plain"]);
    }
    // All inboxes the same.
    for left in [View::ALL_INBOXES, ALL_OTHER] {
        let (work, home) = (
            mixed("me@work.example", "w-"),
            mixed("me@home.example", "h-"),
        );
        let mut app = gpui::TestAppContext::single();
        let (_one, _, mirador, cx) = launched_after(&mut app, &[work, home], |ids| {
            switched_on();
            let place = crate::place::Place::of(&ids[0], left, None).expect("a place");
            crate::place::save(place);
        });
        wait(cx, Duration::from_secs(5));
        assert_eq!(on(&mirador, cx), ALL_FOCUSED, "left on {left:?}");
        assert_eq!(rows(&mirador, cx).len(), 6);
    }
    // Any other mailbox is where it was left.
    let fake = mixed("me@example.com", "");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_after(&mut app, &[fake], |ids| {
        switched_on();
        let place = crate::place::Place::of(&ids[0], View::Sent, None).expect("a place");
        crate::place::save(place);
    });
    assert_eq!(on(&mirador, cx), View::Sent);
}

#[test]
fn a_notification_opens_the_tab_its_mail_is_in() {
    let fake = mixed("me@example.com", "");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) =
        launched_after(&mut app, std::slice::from_ref(&fake), |_| switched_on());
    let open = |mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, id: &str| {
        mirador.update(cx, |n, cx| n.open_thread(id.to_string(), cx));
        cx.run_until_parked();
        let shown = mirador.read_with(cx, |n, _| n.mails[n.selected].id.clone());
        assert_eq!(shown.as_deref(), Some(id));
    };
    // One not listed yet, nor seen since: found by asking for it.
    open(&mirador, cx, "news");
    assert_eq!(on(&mirador, cx), View::Other);
    open(&mirador, cx, "person");
    assert_eq!(on(&mirador, cx), FOCUSED);
    go(&mirador, cx, View::Starred);
    open(&mirador, cx, "list");
    assert_eq!(on(&mirador, cx), View::Other);
    // It stays where the mail is.
    open(&mirador, cx, "news");
    assert_eq!(on(&mirador, cx), View::Other);
}

/// What the row menu offers for these rows, by thread id.
fn offered(
    mirador: &Entity<Mirador>,
    cx: &mut gpui::VisualTestContext,
    ids: &[&str],
) -> Option<View> {
    mirador.read_with(cx, |n, _| {
        let at = |id: &&str| n.mails.iter().position(|m| m.id.as_deref() == Some(*id));
        let rows: Vec<usize> = ids.iter().map(|id| at(id).expect("listed")).collect();
        n.focus_choice(&rows)
    })
}

#[test]
fn a_sender_is_put_in_the_other_tab_from_the_row_menu() {
    let fake = mixed("me@example.com", "");
    // Two people in one conversation: whose mail it would be about isn't clear.
    let mut two = Fake::thread("two", &["INBOX", "CATEGORY_PERSONAL"], 1_000);
    let someone = |address: &str| mail::Met {
        from: mail::Person {
            name: String::new(),
            address: address.into(),
        },
        ..Default::default()
    };
    two.people = vec![someone("ana@a.example"), someone("ben@b.example")];
    fake.add(two);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    assert_eq!(offered(&mirador, cx, &["person"]), None, "not divided");
    switch(&mirador, cx, true);
    assert_eq!(offered(&mirador, cx, &["person"]), Some(View::Other));
    assert_eq!(
        offered(&mirador, cx, &["person", "alert"]),
        Some(View::Other)
    );
    assert_eq!(offered(&mirador, cx, &["two"]), None);
    assert_eq!(offered(&mirador, cx, &["person", "two"]), None);

    mirador.update(cx, |n, cx| {
        let row = n
            .mails
            .iter()
            .position(|m| m.id.as_deref() == Some("alert"));
        n.row_action(row.expect("listed"), RowAction::AlwaysOther, cx);
    });
    cx.run_until_parked();
    let chosen = |fake: &Fake| fake.chosen.lock().unwrap().clone();
    let alert = ("alert@senders.example".to_string(), Some(Category::Forums));
    assert_eq!(chosen(&fake), std::slice::from_ref(&alert));
    let said = mirador
        .read_with(cx, |n, _| n.notice.clone())
        .unwrap_or_default();
    assert!(
        said.contains("The alert") && said.contains("Other"),
        "{said}"
    );

    go(&mirador, cx, View::Other);
    assert_eq!(offered(&mirador, cx, &["news", "list"]), Some(FOCUSED));
    mirador.update(cx, |n, cx| n.always_show_in(&[0, 1], FOCUSED, cx));
    cx.run_until_parked();
    let news = ("news@senders.example".to_string(), Some(Category::Updates));
    let list = ("list@senders.example".to_string(), Some(Category::Updates));
    assert_eq!(chosen(&fake), [alert, news, list]);
}

#[test]
fn the_tabs_are_drawn_pressed_and_said() {
    let fake = mixed("me@example.com", "");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_after(&mut app, &[fake], |_| switched_on());
    screen_reader_on(cx);
    let tree = A11yTree::of(cx);
    let (focused, other) = (t!("app-view-focused"), t!("app-view-other"));
    assert_eq!(tree.expect("Tab", &focused).selected(), Some(true));
    assert_eq!(tree.expect("Tab", &other).selected(), Some(false));
    assert!(tree.find("Tab", &t!("list-filter-all")).is_none());
    press(cx, &tree.expect("Tab", &other));
    redraw(cx);
    let tree = A11yTree::of(cx);
    assert_eq!(on(&mirador, cx), View::Other);
    assert_eq!(tree.expect("Tab", &other).selected(), Some(true));

    // Unread beside them, on and off.
    press(cx, &tree.expect("Button", &t!("list-filter-unread")));
    redraw(cx);
    assert_eq!(rows(&mirador, cx), ["news*"]);
    let tree = A11yTree::of(cx);
    press(cx, &tree.expect("Button", &t!("list-filter-unread")));
    redraw(cx);
    assert_eq!(rows(&mirador, cx), ["news*", "list"]);
}

#[test]
fn the_tabs_keep_their_words_in_the_narrowest_list() {
    let fake = mixed("me@example.com", "");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_after(&mut app, &[fake], |_| switched_on());
    mirador.update(cx, |n, cx| {
        let room = list::LIST_MIN - 1. - list::LIST_LEFT - list::LIST_RIGHT;
        for (unread, counted) in [(0, true), (7, true), (4_321, false)] {
            // More than a page of each: the server's numbers are shown.
            n.next_pages.insert(FOCUSED, "1".into());
            for id in ["CATEGORY_PERSONAL", "CATEGORY_PROMOTIONS"] {
                n.counts.insert(id.into(), (unread, unread));
            }
            let look = n.tabs_look(room, None, cx);
            let fit = list::HeaderFit::new(room, look.switch(), None);
            assert!(fit.labels, "{unread} unread: words, not icons");
            if counted {
                assert!(look.counted, "{unread} unread fits");
            }
        }
    });
}

/// The first time the inbox is divided, a large one's halves take a while to read and the
/// server may not answer for minutes: Inbox zero is never what shows meanwhile.
#[test]
fn turned_on_with_a_slow_server_the_inbox_shows_what_is_kept_at_once() {
    let fake = mixed("me@example.com", "");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    screen_reader_on(cx);
    assert_eq!(rows(&mirador, cx).len(), 5);
    fake.rate_limited.store(true, Ordering::SeqCst);
    mirador.update(cx, |n, cx| {
        n.set_focused_inbox(true, cx);
        n.read_slowly(cx);
        assert_eq!(n.mailbox, FOCUSED);
        assert!(matches!(n.status, Status::Loading));
        assert!(!n.zero_while_loading(), "loading, not Inbox zero");
    });
    until(&mirador, cx, |n| !n.mails.is_empty());
    assert_eq!(on(&mirador, cx), FOCUSED);
    assert_eq!(rows(&mirador, cx), ["person*", "alert", "plain"]);
    mirador.update(cx, |n, cx| n.show_focus_tab(View::Other, cx));
    until(&mirador, cx, |n| {
        n.mailbox == View::Other && !n.mails.is_empty()
    });
    assert_eq!(rows(&mirador, cx), ["news*", "list"]);
}

/// A tab with nothing kept and more of it on a server that does not answer is loading.
#[test]
fn a_tab_the_server_keeps_waiting_is_never_inbox_zero() {
    let fake = Fake::new("me@example.com");
    let now = chrono::Utc::now().timestamp_millis();
    for n in 0..400 {
        let of = if n < 390 {
            "CATEGORY_PERSONAL"
        } else {
            "CATEGORY_PROMOTIONS"
        };
        fake.add(Fake::thread(
            &format!("t{n}"),
            &["INBOX", of],
            now - n * 60_000,
        ));
    }
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    screen_reader_on(cx);
    // Only the top of the inbox is kept.
    let kept = mirador.read_with(cx, |n, _| n.db_of(&ids[0]).expect("its mail").counts());
    let (kept, _) = kept.expect("counts");
    assert!(kept < 390, "{kept} kept");
    fake.rate_limited.store(true, Ordering::SeqCst);
    mirador.update(cx, |n, cx| n.set_focused_inbox(true, cx));
    until(&mirador, cx, |n| {
        n.mailbox == FOCUSED && n.opening.is_none()
    });
    assert!(
        !rows(&mirador, cx).is_empty(),
        "Focused has what is kept of it"
    );
    mirador.update(cx, |n, cx| {
        n.show_focus_tab(View::Other, cx);
        n.read_slowly(cx);
    });
    // Nothing of it is kept, so it is asked of the server, which does not answer.
    until(&mirador, cx, |n| {
        n.mailbox == View::Other && n.opening.is_none()
    });
    mirador.read_with(cx, |n, _| {
        assert_eq!(n.mailbox, View::Other);
        assert!(matches!(n.status, Status::Loading));
        assert!(!n.zero_while_loading());
    });
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    let tree = A11yTree::of(cx);
    tree.expect("Status", &t!("list-loading-a11y"));
    assert!(tree.find("Status", &t!("list-inbox-zero")).is_none());
}

/// With nothing in one tab, Inbox zero shows and still leads to the other.
#[test]
fn an_empty_tab_still_leads_to_the_other() {
    let fake = mixed("me@example.com", "");
    fake.threads
        .lock()
        .unwrap()
        .retain(|t| t.id == "news" || t.id == "list");
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_after(&mut app, &[fake], |_| switched_on());
    screen_reader_on(cx);
    let (focused, other) = (t!("app-view-focused"), t!("app-view-other"));
    let tree = A11yTree::of(cx);
    assert_eq!(on(&mirador, cx), FOCUSED);
    tree.expect("Status", &t!("list-inbox-zero"));
    assert_eq!(tree.expect("Tab", &focused).selected(), Some(true));
    press(cx, &tree.expect("Tab", &other));
    redraw(cx);
    assert_eq!(on(&mirador, cx), View::Other);
    assert_eq!(rows(&mirador, cx), ["news*", "list"]);
    let tree = A11yTree::of(cx);
    assert!(tree.find("Status", &t!("list-inbox-zero")).is_none());
    press(cx, &tree.expect("Tab", &focused));
    redraw(cx);
    A11yTree::of(cx).expect("Status", &t!("list-inbox-zero"));
}

/// The rows on screen, without what says they are unread, once they are these.
fn until_rows(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, wanted: &[&str]) {
    let start = std::time::Instant::now();
    loop {
        let now: Vec<String> = mirador.read_with(cx, |n, _| {
            n.mails
                .iter()
                .zip(&n.done)
                .filter(|(_, done)| !**done)
                .filter_map(|(m, _)| m.id.clone())
                .collect()
        });
        if now == wanted {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{now:?}, not {wanted:?}"
        );
        cx.executor().tick();
    }
}

fn sorts_by(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, strength: Strength) {
    mirador.update(cx, |n, cx| {
        n.change_sorting(|rules| rules.set_strength(strength), cx)
    });
}

/// How strict Focused is and what goes to Other change what is on screen at once, from the
/// mail kept here: the server is out of reach the whole time.
#[test]
fn the_list_follows_the_strength_and_the_switches_at_once() {
    let fake = mixed("me@example.com", "");
    fake.sort_here();
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) =
        launched_after(&mut app, std::slice::from_ref(&fake), |_| switched_on());
    assert_eq!(on(&mirador, cx), FOCUSED);
    until_rows(&mirador, cx, &["person", "alert", "plain"]);
    go(&mirador, cx, View::Other);
    until_rows(&mirador, cx, &["news", "list"]);
    go(&mirador, cx, FOCUSED);
    // The alert is open, and stays so while others leave.
    mirador.update(cx, |n, _| n.selected = 1);
    cx.run_until_parked();
    let open = |mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext| {
        mirador.read_with(cx, |n, _| n.mails[n.selected].id.clone().unwrap())
    };
    assert_eq!(open(&mirador, cx), "alert");
    fake.rate_limited.store(true, Ordering::SeqCst);

    sorts_by(&mirador, cx, Strength::Strict);
    until_rows(&mirador, cx, &["alert", "plain"]);
    assert_eq!(open(&mirador, cx), "alert");
    // The other tab, listed before, has them.
    mirador.update(cx, |n, cx| n.show_focus_tab(View::Other, cx));
    until_rows(&mirador, cx, &["person", "news", "list"]);
    sorts_by(&mirador, cx, Strength::Relaxed);
    until_rows(&mirador, cx, &["news"]);
    mirador.update(cx, |n, cx| {
        n.change_sorting(|rules| rules.set(Kind::Newsletters, false), cx)
    });
    until_rows(&mirador, cx, &[]);
    mirador.update(cx, |n, cx| n.show_focus_tab(FOCUSED, cx));
    until_rows(&mirador, cx, &["person", "alert", "news", "list", "plain"]);

    // One after the other, faster than any is sorted: the last is what shows.
    for strength in [Strength::Strict, Strength::Relaxed, Strength::Balanced] {
        sorts_by(&mirador, cx, strength);
    }
    until_rows(&mirador, cx, &["person", "alert", "news", "plain"]);
    crate::settings::flush();
    let saved = crate::settings::load().inbox_sorting;
    assert_eq!(saved.strength(), Strength::Balanced);
    assert!(!saved.takes(Kind::Newsletters), "stays as it was set");

    // The server back: it agrees with what is shown.
    fake.rate_limited.store(false, Ordering::SeqCst);
    mirador.update(cx, |n, cx| n.reload(cx));
    cx.run_until_parked();
    until_rows(&mirador, cx, &["person", "alert", "news", "plain"]);
}

/// A sender put in a tab leaves the other at once, and comes back once forgotten.
#[test]
fn a_sender_put_in_a_tab_moves_there_without_the_server() {
    let fake = mixed("me@example.com", "");
    fake.sort_here();
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) =
        launched_after(&mut app, std::slice::from_ref(&fake), |_| switched_on());
    until_rows(&mirador, cx, &["person", "alert", "plain"]);
    fake.rate_limited.store(true, Ordering::SeqCst);
    mirador.update(cx, |n, cx| n.always_show_in(&[0], View::Other, cx));
    until_rows(&mirador, cx, &["alert", "plain"]);
    mirador.update(cx, |n, cx| {
        let address = "person@senders.example".to_string();
        n.choose_sender(ids[0].clone(), address, None, cx)
    });
    until_rows(&mirador, cx, &["person", "alert", "plain"]);
}

/// Settings brought in from a file sort by its rules from then on.
#[test]
fn an_imported_backup_brings_the_rules() {
    let fake = mixed("me@example.com", "");
    fake.sort_here();
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) =
        launched_after(&mut app, std::slice::from_ref(&fake), |_| switched_on());
    until_rows(&mirador, cx, &["person", "alert", "plain"]);
    let file = |mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext| {
        let bytes = mirador.read_with(cx, |n, _| n.backup_file(&HashMap::new()).expect("exported"));
        mirador_core::backup::Backup::read(&bytes).expect("a backup")
    };
    let balanced = file(&mirador, cx);
    sorts_by(&mirador, cx, Strength::Strict);
    until_rows(&mirador, cx, &["alert", "plain"]);
    let strict = file(&mirador, cx);
    mirador.update(cx, |n, cx| n.import_backup(&balanced, cx));
    until_rows(&mirador, cx, &["person", "alert", "plain"]);
    mirador.update(cx, |n, cx| n.import_backup(&strict, cx));
    until_rows(&mirador, cx, &["alert", "plain"]);
}
