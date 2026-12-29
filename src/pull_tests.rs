//! Pull to refresh lets the list go back exactly where it was: a trackpad gesture as macOS
//! sends it (fingers down, moved, lifted, then the momentum as more moves), in GPUI's test
//! app with a server in memory, as `app_tests`.

use super::app_tests::launched_with;
use super::list::{CLOSE_SECONDS, PULL_TRIGGER, Slot, rubber_band};
use super::*;
use gpui::{Bounds, Modifiers, Pixels, ScrollDelta, ScrollEvent, TouchPhase, point};
use mirador_core::testing::Fake;

/// A server with `count` conversations in the inbox, a minute apart.
fn inbox_of(count: usize) -> Arc<Fake> {
    let fake = Fake::new("me@example.com");
    let now = chrono::Utc::now().timestamp_millis();
    for i in 0..count {
        let at = now - (i as i64 + 1) * 60_000;
        fake.add(Fake::thread(&format!("t{i}"), &["INBOX"], at));
    }
    fake
}

/// One trackpad event over the list's rows, `dy` points down (the list's content follows).
fn wheel(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext, dy: f32, phase: TouchPhase) {
    let over = mirador.read_with(cx, |n, _| n.list_scroll.bounds().center());
    cx.simulate_event(ScrollEvent {
        position: over,
        delta: ScrollDelta::Pixels(point(px(0.), to_screen(dy))),
        modifiers: Modifiers::none(),
        touch_phase: phase,
        source: Default::default(),
    });
}

/// Fingers down, `moves` moves of `dy` each, fingers up; then the momentum macOS sends after
/// them, which comes as more moves.
fn gesture(
    mirador: &Entity<Mirador>,
    cx: &mut gpui::VisualTestContext,
    dy: f32,
    moves: usize,
    momentum: &[f32],
) {
    wheel(mirador, cx, 0., TouchPhase::Started);
    for _ in 0..moves {
        wheel(mirador, cx, dy, TouchPhase::Moved);
    }
    wheel(mirador, cx, 0., TouchPhase::Ended);
    for &dy in momentum {
        wheel(mirador, cx, dy, TouchPhase::Moved);
    }
    cx.run_until_parked();
}

fn scroll(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) -> f32 {
    mirador.read_with(cx, |n, _| from_screen(n.list_scroll.offset().y))
}

/// The list's first day heading, where it is drawn.
fn heading(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) -> Bounds<Pixels> {
    let age = mirador.read_with(cx, |n, _| {
        n.list_slots(&n.visible())
            .into_iter()
            .find_map(|s| match s {
                Slot::Header(age) => Some(age),
                _ => None,
            })
            .expect("a day heading")
    });
    // GPUI looks selectors up by a `'static` name.
    let selector: &'static str = format!("list-heading-{age:?}").leak();
    cx.debug_bounds(selector).expect("the day heading drawn")
}

/// Waits until the strip has had time to close, and draws the list again.
fn closed(mirador: &Entity<Mirador>, cx: &mut gpui::VisualTestContext) {
    std::thread::sleep(Duration::from_secs_f32(CLOSE_SECONDS + 0.1));
    mirador.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

/// The list at its top, as it was before the pull: no strip and no gap left above the
/// rows, the heading where it was and none pinned.
fn back_in_place(
    mirador: &Entity<Mirador>,
    cx: &mut gpui::VisualTestContext,
    before: Bounds<Pixels>,
) {
    assert_eq!(scroll(mirador, cx), 0.);
    mirador.read_with(cx, |n, _| {
        assert_eq!(n.pull, 0.);
        assert_eq!(n.pull_height(), None, "the strip has closed");
    });
    assert_eq!(heading(mirador, cx), before);
    assert!(cx.debug_bounds("list-pinned-heading").is_none());
}

/// A pull of `moves` moves of 8 points, as `pull_list` follows it (the swipe holds the
/// gesture's first points back before it knows it is no swipe).
fn pulled(moves: usize) -> f32 {
    rubber_band(8. * moves.saturating_sub(1) as f32)
}

#[test]
fn a_short_pull_let_go_settles_exactly_where_the_list_was() {
    let fake = inbox_of(40);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    assert!(mirador.read_with(cx, |n, _| n.list_laid_out()));
    let before = heading(&mirador, cx);
    assert_eq!(scroll(&mirador, cx), 0.);
    assert!(pulled(6) < PULL_TRIGGER);
    // A short pull, let go with the fingers flicking back up: the momentum after it is the
    // pull's and never scrolls the list while the strip closes.
    gesture(&mirador, cx, 8., 6, &[-6., -9., -7., -5., -3., -2., -1.]);
    assert_eq!(scroll(&mirador, cx), 0.);
    mirador.read_with(cx, |n, _| assert!(!n.pull_hold));
    closed(&mirador, cx);
    back_in_place(&mirador, cx, before);
    // A scroll after it scrolls, its momentum too.
    gesture(&mirador, cx, -8., 6, &[]);
    let at_lift = scroll(&mirador, cx);
    assert!(at_lift < 0., "{at_lift}");
    for dy in [-8., -6., -4.] {
        wheel(&mirador, cx, dy, TouchPhase::Moved);
    }
    cx.run_until_parked();
    assert!(
        scroll(&mirador, cx) < at_lift - 10.,
        "{}",
        scroll(&mirador, cx)
    );
}

#[test]
fn a_pull_that_refreshes_settles_exactly_where_the_list_was() {
    let fake = inbox_of(40);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    let before = heading(&mirador, cx);
    assert!(pulled(25) > PULL_TRIGGER);
    // Past the trigger: the check runs (the server in memory answers at once) and the strip
    // closes after it, the momentum swallowed all along.
    gesture(&mirador, cx, 8., 25, &[-6., -9., -7., -5., -3., -2., -1.]);
    assert_eq!(scroll(&mirador, cx), 0.);
    mirador.read_with(cx, |n, _| assert!(!n.fetching() && !n.pull_hold));
    closed(&mirador, cx);
    back_in_place(&mirador, cx, before);
}

#[test]
fn a_scrolls_momentum_still_scrolls_the_list() {
    let fake = inbox_of(40);
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    // Begun at the top, up the list: no pull, and the momentum carries it on.
    gesture(&mirador, cx, -8., 6, &[]);
    let at_lift = scroll(&mirador, cx);
    assert!(at_lift < 0., "{at_lift}");
    for dy in [-8., -6., -4.] {
        wheel(&mirador, cx, dy, TouchPhase::Moved);
    }
    cx.run_until_parked();
    assert!(
        scroll(&mirador, cx) < at_lift - 10.,
        "{}",
        scroll(&mirador, cx)
    );
    // Back up past the top, with its momentum: back at the top, and no pull from it.
    gesture(&mirador, cx, 8., 10, &[8., 6., 4.]);
    assert_eq!(scroll(&mirador, cx), 0.);
    mirador.read_with(cx, |n, _| {
        assert_eq!(n.pull, 0.);
        assert_eq!(n.pull_height(), None);
    });
}
