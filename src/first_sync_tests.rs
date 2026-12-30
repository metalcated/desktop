//! A mail service that asks Mirador to slow down: the account is left alone for a while,
//! longer each time, and the first load waits it out (in GPUI's test app, with servers in
//! memory, as `app_tests`).

use super::app_tests::launched_with;
use super::*;
use mirador_core::testing::Fake;

fn limit() -> anyhow::Error {
    anyhow::Error::new(mail::RateLimited)
}

#[test]
fn a_limit_holds_the_account_back_longer_each_time_until_it_answers() {
    let fake = Fake::new("me@example.com");
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) = launched_with(&mut app, &[fake]);
    let id = ids[0].clone();
    mirador.update(cx, |mirador, cx| {
        // Never a real notification from a test.
        mirador.settings.notifications = false;
        mirador.feed_checked(&id, Some(&limit()), cx);
        assert_eq!(mirador.cooldowns[&id].0, 1);
        let left = mirador.cooling_left(&id).expect("held back");
        assert!(left <= first_sync::cool_wait(1) && left > first_sync::cool_wait(1) / 2);
        let Some(menus::Pill::Cooldown { account, left, .. }) = mirador.cooldown_pill() else {
            panic!("no cooldown card");
        };
        assert_eq!((account.as_str(), left.is_some()), ("me@example.com", true));

        // Another request's limit while it waits is the same one.
        mirador.feed_checked(&id, Some(&limit()), cx);
        assert_eq!(mirador.cooldowns[&id].0, 1);

        // One after the wait is the next in a row: twice as long.
        mirador.cooldowns.get_mut(&id).expect("held back").1 = std::time::Instant::now();
        mirador.feed_checked(&id, Some(&limit()), cx);
        assert_eq!(mirador.cooldowns[&id].0, 2);
        assert!(mirador.cooling_left(&id).expect("held back") > first_sync::cool_wait(1));

        // An answer ends it, and its card.
        mirador.feed_checked(&id, None, cx);
        assert!(mirador.cooling_left(&id).is_none() && mirador.cooldown_pill().is_none());
    });
}

/// The card is the same all through a second. It is drawn again whenever it changes, and on
/// Linux drawing it draws the window, which asks what the card shows: one that changed each
/// time never let the window rest.
#[test]
fn the_countdown_changes_once_a_second() {
    let whole = first_sync::cool_wait(1);
    let at = |millis| first_sync::countdown(Some(std::time::Duration::from_millis(millis)), whole);
    assert_eq!(at(7_900), at(7_100));
    assert_eq!(at(7_100).0.as_deref(), Some("0:07"));
    assert!(at(6_900).1 > at(7_100).1);
    assert_eq!(first_sync::countdown(None, whole), (None, 1.));
}

#[test]
fn offline_ends_a_cooldown_and_another_error_starts_none() {
    let fake = Fake::new("me@example.com");
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) = launched_with(&mut app, &[fake]);
    let id = ids[0].clone();
    mirador.update(cx, |mirador, cx| {
        mirador.settings.notifications = false;
        mirador.feed_checked(&id, Some(&anyhow::anyhow!("connection reset")), cx);
        assert!(mirador.cooldowns.is_empty());
        mirador.feed_checked(&id, Some(&limit()), cx);
        mirador.feed_checked(&id, Some(&anyhow::Error::new(mail::Offline)), cx);
        assert!(mirador.cooldowns.is_empty());
    });
}

#[test]
fn the_first_load_waits_out_a_limit_and_says_why_after_a_while() {
    let fake = Fake::new("me@example.com");
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) = launched_with(&mut app, &[fake]);
    let id = ids[0].clone();
    mirador.update(cx, |mirador, cx| {
        mirador.settings.notifications = false;
        // Nothing has loaded yet.
        mirador.mails.clear();
        mirador.status = Status::Loading;

        // Another error is no wait: "Something went wrong".
        assert!(!mirador.wait_out_busy(&anyhow::anyhow!("bad password"), cx));

        assert!(mirador.wait_out_busy(&limit(), cx));
        assert!(mirador.wait_out_busy(&limit(), cx));
        assert!(mirador.busy_tries == 2 && mirador.status == Status::Loading);
        // The account is held back, as for any other request of it.
        assert!(mirador.cooling_left(&id).is_some());
        // Not said at once: a short wait needs no words.
        assert_eq!(mirador.busy_note(), None);
        let now = std::time::Instant::now();
        // None on a clock started less than 16 s ago (a machine just booted): the note
        // cannot be waited for then, and is not checked.
        let then = now.checked_sub(Duration::from_secs(16));
        if let Some(then) = then {
            mirador.busy_since = Some((then, now));
            assert_eq!(mirador.busy_note(), Some(t!("app-loading-rate-limited")));
        }

        // A server too slow to answer is said as that.
        assert!(mirador.wait_out_busy(&anyhow::Error::new(crate::checking::TooSlow), cx));
        if then.is_some() {
            assert_eq!(mirador.busy_note(), Some(t!("app-loading-slow")));
        }

        // Once loaded, there is nothing to wait out.
        mirador.loaded();
        assert_eq!((mirador.busy_note(), mirador.busy_tries), (None, 0));
        assert!(!mirador.wait_out_busy(&limit(), cx));
    });
}
