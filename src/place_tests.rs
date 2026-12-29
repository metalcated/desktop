//! The list keeps its place: a check for new mail, whenever it comes, neither shortens the
//! list as far as it was scrolled nor moves what is on screen (in GPUI's test app, with
//! servers in memory, as `app_tests`).

use super::app_tests::{launched_after, launched_with, left_on_all_inboxes, rows};
use super::*;
use mirador_core::testing::Fake;

/// A server with `count` conversations in the inbox, a minute apart: `{name}0` the newest.
fn inbox_of(email: &str, name: &str, count: usize) -> Arc<Fake> {
    let fake = Fake::new(email);
    let now = chrono::Utc::now().timestamp_millis();
    for i in 0..count {
        let at = now - (i as i64 + 1) * 60_000;
        fake.add(Fake::thread(&format!("{name}{i}"), &["INBOX"], at));
    }
    fake
}

/// `{name}0` to `{name}{count - 1}`.
fn named(name: &str, count: usize) -> Vec<String> {
    (0..count).map(|i| format!("{name}{i}")).collect()
}

/// New mail, which the change feed tells of.
fn arrives(fake: &Fake, id: &str) {
    let now = chrono::Utc::now().timestamp_millis();
    fake.add(Fake::thread(id, &["INBOX"], now));
    fake.changes.lock().unwrap().threads = vec![id.to_string()];
}

/// Loads pages until at least `count` conversations are listed.
fn list_down_to(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, count: usize) {
    for _ in 0..200 {
        if rows(mirador, cx).len() >= count {
            return;
        }
        mirador.update(cx, |mirador, cx| mirador.load_more(cx));
        cx.run_until_parked();
    }
    panic!("only {} listed", rows(mirador, cx).len());
}

fn check(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) {
    mirador.update(cx, |mirador, cx| mirador.refresh(cx));
    cx.run_until_parked();
}

#[test]
fn a_check_keeps_a_long_list_as_far_as_it_was_scrolled() {
    let fake = inbox_of("me@example.com", "t", 900);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    list_down_to(&mirador, cx, 600);
    let listed = rows(&mirador, cx);
    check(&mirador, cx);
    assert_eq!(rows(&mirador, cx).len(), listed.len());
    assert_eq!(rows(&mirador, cx), listed);
    // The next pages go on from there, with no gap and nothing twice.
    list_down_to(&mirador, cx, 900);
    assert_eq!(rows(&mirador, cx), named("t", 900));
}

#[test]
fn a_check_takes_out_what_is_gone_however_far_down() {
    let fake = inbox_of("me@example.com", "t", 900);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    list_down_to(&mirador, cx, 600);
    let listed = rows(&mirador, cx);
    fake.threads.lock().unwrap().retain(|t| t.id != "t550");
    fake.changes.lock().unwrap().threads = vec!["t550".to_string()];
    check(&mirador, cx);
    let now = rows(&mirador, cx);
    assert!(!now.contains(&"t550".to_string()));
    assert!(now.len() >= listed.len() - 1, "{}", now.len());
}

#[test]
fn a_page_that_comes_while_a_check_is_on_its_way_stays() {
    let fake = inbox_of("me@example.com", "t", 400);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    list_down_to(&mirador, cx, 100);
    let before = rows(&mirador, cx).len();
    // The check has read the list as deep as it was; the page is in before its answer.
    mirador.update(cx, |mirador, cx| {
        mirador.refresh(cx);
        assert!(mirador.fetching());
        mirador.load_more(cx);
        assert!(mirador.loading_more);
    });
    cx.run_until_parked();
    let listed = rows(&mirador, cx);
    assert!(listed.len() > before, "{} of {before}", listed.len());
    assert_eq!(listed, named("t", listed.len()));
    list_down_to(&mirador, cx, 400);
    assert_eq!(rows(&mirador, cx), named("t", 400));
}

/// Where conversation `id`'s row is on screen, from the top of the list's view.
fn on_screen(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, id: &str) -> f32 {
    mirador.read_with(cx, |mirador, _| {
        let slots = mirador.list_slots(&mirador.visible());
        let k = slots
            .iter()
            .position(|s| {
                matches!(*s, super::list::Slot::Row(i) if mirador.mails[i].id.as_deref() == Some(id))
            })
            .expect("listed");
        super::list::slot_top(&slots, k, mirador.row_text().height())
            + from_screen(mirador.list_scroll.offset().y)
    })
}

#[test]
fn new_mail_above_moves_nothing_on_screen_unless_at_the_top() {
    let fake = inbox_of("me@example.com", "t", 300);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    list_down_to(&mirador, cx, 200);
    let scroll = |mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext| {
        mirador.read_with(cx, |mirador, _| from_screen(mirador.list_scroll.offset().y))
    };
    // At the top, it shows there.
    assert!(mirador.read_with(cx, |mirador, _| mirador.list_laid_out()));
    arrives(&fake, "n1");
    check(&mirador, cx);
    assert_eq!(rows(&mirador, cx)[0], "n1");
    assert_eq!(scroll(&mirador, cx), 0.);
    // Further down, the rows on screen stay where they are.
    mirador.update(cx, |mirador, cx| {
        let row_h = mirador.row_text().height();
        let to = gpui::point(px(0.), to_screen(-60. * row_h));
        mirador.list_scroll.set_offset(to);
        cx.notify();
    });
    cx.run_until_parked();
    let before = on_screen(&mirador, cx, "t62");
    arrives(&fake, "n2");
    check(&mirador, cx);
    assert_eq!(rows(&mirador, cx)[0], "n2");
    let after = on_screen(&mirador, cx, "t62");
    assert!((after - before).abs() < 1., "from {before} to {after}");
    // Nor without the kept mail, where the change feed is put into the list itself.
    mirador.update(cx, |mirador, _| {
        mirador.dbs.clear();
        let record = mirador.record_for(mirador.mailbox);
        mirador.synced_to.insert(record, "1".into());
        mirador.paged.insert(mirador.mailbox);
    });
    arrives(&fake, "n3");
    check(&mirador, cx);
    assert_eq!(rows(&mirador, cx)[0], "n3");
    let after = on_screen(&mirador, cx, "t62");
    assert!((after - before).abs() < 1., "from {before} to {after}");
}

#[test]
fn a_check_keeps_all_inboxes_as_far_as_they_were_scrolled() {
    let work = inbox_of("me@work.example", "w", 800);
    let home = inbox_of("me@home.example", "h", 800);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) =
        launched_after(&mut app, &[work, home], |ids| left_on_all_inboxes(&ids[0]));
    assert_eq!(mirador.read_with(cx, |n, _| n.mailbox), View::ALL_INBOXES);
    list_down_to(&mirador, cx, 1200);
    let of = |listed: &[String], name: &str| {
        listed
            .iter()
            .filter(|id| id.starts_with(name))
            .cloned()
            .collect::<Vec<_>>()
    };
    let listed = rows(&mirador, cx);
    check(&mirador, cx);
    let now = rows(&mirador, cx);
    assert!(
        now.len() >= listed.len(),
        "{} of {}",
        now.len(),
        listed.len()
    );
    list_down_to(&mirador, cx, 1600);
    let all = rows(&mirador, cx);
    assert_eq!(of(&all, "w"), named("w", 800));
    assert_eq!(of(&all, "h"), named("h", 800));
}

#[test]
fn offline_an_account_that_opens_late_brings_its_kept_mail_to_all_inboxes() {
    let servers = [
        inbox_of("me@work.example", "w", 60),
        inbox_of("me@home.example", "h", 60),
    ];
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) =
        launched_after(&mut app, &servers, |ids| left_on_all_inboxes(&ids[0]));
    assert!(rows(&mirador, cx).contains(&"h0".to_string()));
    mirador.update(cx, |mirador, cx| mirador.select_mailbox(View::Inbox, cx));
    cx.run_until_parked();
    // The second's connection and store let go, as at launch before its sign-in is found.
    mirador.update(cx, |mirador, cx| {
        mirador.others.remove(&ids[1]);
        mirador.other_stores.remove(&ids[1]);
        mirador.forget_db(&ids[1]);
        mirador.forget_every();
        mirador.select_mailbox(View::ALL_INBOXES, cx);
    });
    cx.run_until_parked();
    let listed = rows(&mirador, cx);
    assert!(listed.contains(&"w0".to_string()));
    assert!(!listed.contains(&"h0".to_string()));
    for fake in &servers {
        fake.offline
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
    // A click asked for a conversation that no kept mail has.
    let wanted = mailbox::Wanted {
        account: ids[1].clone(),
        id: "new".into(),
        listings: 1,
    };
    mirador.update(cx, |mirador, cx| {
        mirador.open_when_listed = Some(wanted.clone());
        mirador.connect_others(cx);
    });
    cx.run_until_parked();
    let listed = rows(&mirador, cx);
    assert!(listed.contains(&"w0".to_string()));
    assert!(listed.contains(&"h0".to_string()));
    // No server has listed anything: it is still asked for.
    let still = mirador.read_with(cx, |mirador, _| mirador.open_when_listed.clone());
    assert_eq!(still, Some(wanted));
}

#[test]
fn a_click_that_opens_mirador_opens_mail_that_came_while_it_was_closed() {
    let servers = [
        inbox_of("me@work.example", "w", 3),
        inbox_of("me@home.example", "h", 3),
        inbox_of("me@club.example", "c", 3),
    ];
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, ..) = launched_with(&mut app, &servers);
    // No kept mail has it, only the checks of its account.
    arrives(&servers[2], "new");
    let (mirador, cx) = app.add_window_view(|_, cx| {
        let mut mirador = Mirador::new(cx);
        mirador.open_thread(format!("acct:{}:new", ids[2]), cx);
        mirador
    });
    for _ in 0..10 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    mirador.read_with(cx, |mirador, _| {
        assert!(mirador.opened.is_some());
        assert_eq!(mirador.mails[mirador.selected].id.as_deref(), Some("new"));
    });
}

#[test]
fn a_check_started_before_an_account_connected_leaves_its_mail() {
    let servers = [
        inbox_of("me@work.example", "w", 60),
        inbox_of("me@home.example", "h", 60),
    ];
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) =
        launched_after(&mut app, &servers, |ids| left_on_all_inboxes(&ids[0]));
    assert!(rows(&mirador, cx).contains(&"h0".to_string()));
    // The check asks the first account alone: the second connects right after it starts.
    mirador.update(cx, |mirador, cx| {
        let second = mirador.others.remove(&ids[1]).expect("connected");
        mirador.refresh(cx);
        assert!(mirador.fetching());
        mirador.others.insert(ids[1].clone(), second);
    });
    // At every step: gone for a moment would be a flicker.
    while cx.executor().tick() {
        assert!(rows(&mirador, cx).contains(&"h0".to_string()));
    }
    assert!(!mirador.read_with(cx, |mirador, _| mirador.fetching()));
}

#[test]
fn the_row_lit_for_space_comes_into_view_once_as_it_lights() {
    let fake = inbox_of("me@example.com", "t", 300);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    list_down_to(&mirador, cx, 200);
    assert!(mirador.read_with(cx, |mirador, _| mirador.list_laid_out()));
    let view_h = mirador.read_with(cx, |mirador, _| mirador.list_scroll.bounds().size.height);
    let view_h = from_screen(view_h);
    let unread_only = |mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, id: &str| {
        mirador.update(cx, |mirador, cx| {
            for m in &mut mirador.mails {
                m.unread = m.id.as_deref() == Some(id);
            }
            cx.notify();
        });
        cx.run_until_parked();
    };
    // Far below the window, nothing open, the switch off: the list stays at the top.
    unread_only(&mirador, cx, "t150");
    assert!(on_screen(&mirador, cx, "t150") > view_h);
    // On, the row lights, and the list goes down to it.
    mirador.update(cx, |mirador, cx| {
        mirador.settings.space_next_unread = true;
        cx.notify();
    });
    cx.run_until_parked();
    let lit = mirador.read_with(cx, |mirador, _| {
        let i = mirador.space_start().expect("lit");
        mirador.mails[i].id.clone()
    });
    assert_eq!(lit.as_deref(), Some("t150"));
    let top = on_screen(&mirador, cx, "t150");
    assert!((0.0..=view_h).contains(&top), "{top} of {view_h}");
    // Only as it lights: scrolled back up, and the lit row moving on, the list stays put.
    mirador.update(cx, |mirador, cx| {
        mirador.list_scroll.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    });
    cx.run_until_parked();
    unread_only(&mirador, cx, "t180");
    assert!(on_screen(&mirador, cx, "t180") > view_h);
}
