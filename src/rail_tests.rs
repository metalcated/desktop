//! The slim sidebar (`rail.rs`): what is in it, what each icon does, the Accounts section
//! that can be left to it, and the room it takes from the sidebar and the panes.

use super::a11y_tests::{A11yNode, A11yTree, press, redraw, screen_reader_on};
use super::app_tests::{frames, launched_with, server_with};
use super::rail::RAIL;
use super::spaces_tests::{launched_in_spaces, switch};
use super::*;
use crate::sidebar_prefs::SidebarPrefs;

/// Picks what the sidebars have, as Settings does.
fn prefer(
    mirador: &Entity<Mirador>,
    cx: &mut gpui::VisualTestContext,
    change: impl FnOnce(&mut SidebarPrefs),
) {
    mirador.update(cx, |n, cx| {
        let mut prefs = n.sidebar_prefs;
        change(&mut prefs);
        n.set_sidebar_prefs(prefs, cx);
    });
    past_the_slide(cx);
}

/// Past the slides (timed on the clock), drawn again.
fn past_the_slide(cx: &mut gpui::VisualTestContext) {
    cx.run_until_parked();
    std::thread::sleep(Duration::from_secs_f32(PANEL_SLIDE_SECONDS + 0.05));
    frames(cx, 2);
    redraw(cx);
}

/// The slim sidebar's buttons, top to bottom, or none while it is away.
fn buttons(cx: &mut gpui::VisualTestContext) -> Vec<A11yNode> {
    let tree = A11yTree::of(cx);
    let Some(rail) = tree.find("Navigation", &t!("settings-sidebar-slim")) else {
        return Vec::new();
    };
    let all = tree.descendants(&rail).into_iter();
    all.filter(|n| n.role() == "Button").collect()
}

fn button(cx: &mut gpui::VisualTestContext, name: &str) -> A11yNode {
    let all = buttons(cx);
    let found = all.iter().find(|n| n.label() == Some(name)).cloned();
    found.unwrap_or_else(|| panic!("no {name} in the slim sidebar"))
}

fn names(cx: &mut gpui::VisualTestContext) -> Vec<String> {
    let all = buttons(cx).into_iter();
    all.filter_map(|n| n.label().map(str::to_string)).collect()
}

/// The names of what is lit in it.
fn lit(cx: &mut gpui::VisualTestContext) -> Vec<String> {
    let all = buttons(cx).into_iter();
    all.filter(|n| n.selected() == Some(true))
        .filter_map(|n| n.label().map(str::to_string))
        .collect()
}

fn click(cx: &mut gpui::VisualTestContext, what: &'static str) {
    let at = cx.debug_bounds(what).unwrap_or_else(|| panic!("{what}"));
    cx.simulate_click(at.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    redraw(cx);
}

#[test]
fn it_has_the_spaces_accounts_then_mail_and_the_calendar() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _ids, mirador, cx, _work, home) = launched_in_spaces(&mut app);
    screen_reader_on(cx);
    let (all, add) = (t!("sidebar-all-inboxes"), t!("sidebar-add-account"));
    let (mail, calendar) = (t!("sidebar-mail"), t!("calendar-name"));
    assert_eq!(
        names(cx),
        [
            &*all,
            "me@work.example",
            "team@work.example",
            &*add,
            &*mail,
            &*calendar
        ]
    );
    assert_eq!(lit(cx), [&*all, &*mail]);
    // The Space with one account: no All inboxes, as in the sidebar, and the account is lit.
    switch(&mirador, cx, &home);
    past_the_slide(cx);
    assert_eq!(names(cx), ["me@home.example", &*add, &*mail, &*calendar]);
    assert_eq!(lit(cx), ["me@home.example", &*mail]);
}

#[test]
fn an_account_with_unread_mail_says_how_much() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _ids, mirador, cx, _work, _home) = launched_in_spaces(&mut app);
    screen_reader_on(cx);
    let team = mirador.read_with(cx, |n, _| n.settings.accounts[1].id.clone());
    let others = mirador.read_with(cx, |n, _| n.account_id != team);
    assert!(others, "the team's account is not the one shown");
    for (unread, said) in [(0, None), (3, Some(t!("system-taskbar-unread", n = 3_u64)))] {
        mirador.update(cx, |n, cx| {
            n.account_unread.insert(team.clone(), unread);
            cx.notify();
        });
        redraw(cx);
        let account = button(cx, "team@work.example");
        assert_eq!(account.description(), said.as_deref(), "{unread}");
    }
}

#[test]
fn each_icon_does_what_its_row_in_the_sidebar_does() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx, _work, _home) = launched_in_spaces(&mut app);
    screen_reader_on(cx);
    let shown = |cx: &mut gpui::VisualTestContext| {
        mirador.read_with(cx, |n, _| {
            (n.account_id.clone(), n.mailbox, n.calendar.shown)
        })
    };
    // With the pointer: an account's inbox, the other's (last left on every account's), then
    // every one of them.
    click(cx, "rail-account-1");
    assert_eq!(shown(cx), (ids[1].clone(), View::Inbox, false));
    assert_eq!(lit(cx), ["team@work.example", &*t!("sidebar-mail")]);
    click(cx, "rail-account-0");
    assert_eq!(shown(cx), (ids[0].clone(), View::Inbox, false));
    click(cx, "rail-all");
    assert!(mirador.read_with(cx, |n, _| n.mailbox.is_every()));

    // The calendar and back: the mail is as it was left.
    click(cx, "rail-account-1");
    click(cx, "rail-calendar");
    assert!(shown(cx).2);
    assert_eq!(lit(cx), [&*t!("calendar-name")]);
    click(cx, "rail-mail");
    assert_eq!(shown(cx), (ids[1].clone(), View::Inbox, false));
    // Mail again changes nothing.
    click(cx, "rail-mail");
    assert_eq!(shown(cx), (ids[1].clone(), View::Inbox, false));

    // From the calendar to an account's mail, the one shown before it or another.
    for (what, id) in [("rail-account-1", &ids[1]), ("rail-account-0", &ids[0])] {
        click(cx, "rail-calendar");
        assert!(shown(cx).2);
        click(cx, what);
        assert_eq!(shown(cx), (id.clone(), View::Inbox, false), "{what}");
    }

    // By a screen reader's press too.
    let calendar = button(cx, &t!("calendar-name"));
    press(cx, &calendar);
    assert!(shown(cx).2);
    let mail = button(cx, &t!("sidebar-mail"));
    press(cx, &mail);
    assert!(!shown(cx).2);

    // + is Add account, over the window.
    click(cx, "rail-add");
    assert!(mirador.read_with(cx, |n, _| n.account_sheet_over_main()));
}

#[test]
fn the_accounts_can_be_left_to_it_and_come_back_without_it() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx, _work, _home) = launched_in_spaces(&mut app);
    screen_reader_on(cx);
    let accounts = |cx: &mut gpui::VisualTestContext| {
        let tree = A11yTree::of(cx);
        [
            &*t!("sidebar-section-accounts"),
            "me@work.example",
            "team@work.example",
        ]
        .map(|name| tree.find("TreeItem", name).is_some())
    };
    assert_eq!(accounts(cx), [true; 3]);
    prefer(&mirador, cx, |prefs| prefs.accounts = false);
    assert_eq!(accounts(cx), [false; 3]);
    // All inboxes stays in the sidebar, and the accounts in the slim one.
    A11yTree::of(cx).expect("TreeItem", &t!("sidebar-all-inboxes"));
    button(cx, "me@work.example");
    // The keyboard goes over the rows drawn, no more.
    mirador.read_with(cx, |n, _| {
        let rows = n.sidebar_now().rows();
        assert!(
            !rows.iter().any(|row| matches!(
                row,
                SidebarRow::Account(_) | SidebarRow::Section("accounts")
            )),
            "{rows:?}"
        );
    });
    // ⌘1 to ⌘9 keep their numbers.
    for (keys, id) in [("secondary-3", &ids[1]), ("secondary-2", &ids[0])] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        mirador.read_with(cx, |n, _| {
            assert_eq!((&n.account_id, n.mailbox), (id, View::Inbox), "{keys}");
        });
    }

    // Without the slim sidebar nothing else leads to an account: they are back, and leave
    // again with it.
    prefer(&mirador, cx, |prefs| prefs.slim = false);
    assert_eq!(accounts(cx), [true; 3]);
    assert!(names(cx).is_empty());
    prefer(&mirador, cx, |prefs| prefs.slim = true);
    assert_eq!(accounts(cx), [false; 3]);
    assert!(!names(cx).is_empty());
}

#[test]
fn the_calendar_is_above_settings_only_without_it() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _ids, mirador, cx, _work, _home) = launched_in_spaces(&mut app);
    screen_reader_on(cx);
    let name = t!("calendar-name");
    // Its row in the sidebar, and the keyboard's stop on it.
    let in_sidebar = |cx: &mut gpui::VisualTestContext| {
        let tree = A11yTree::of(cx);
        let all = tree
            .all()
            .into_iter()
            .filter(|n| n.role() == "Button" && n.label() == Some(&*name))
            .count();
        let slim = names(cx).iter().filter(|n| **n == *name).count();
        let stop = mirador.read_with(cx, |n, _| {
            n.sidebar_now().rows().contains(&SidebarRow::Calendar)
        });
        (all - slim, stop)
    };
    let shown = |cx: &mut gpui::VisualTestContext| mirador.read_with(cx, |n, _| n.calendar.shown);
    assert_eq!(in_sidebar(cx), (0, false));

    // G then C still opens it, and the keyboard then starts on the mail under it.
    cx.simulate_keystrokes("g c");
    past_the_slide(cx);
    assert!(shown(cx));
    assert_eq!(in_sidebar(cx), (0, false));
    mirador.update(cx, |n, cx| {
        n.focus_sidebar(cx);
        assert_eq!(
            n.sidebar_now().rows()[n.sidebar_cursor],
            n.sidebar_now().here()
        );
        n.open_sidebar_row(cx);
    });
    past_the_slide(cx);
    assert!(!shown(cx), "Return on it goes back to the mail");

    // The command palette leads there, as to the accounts left to the slim sidebar.
    prefer(&mirador, cx, |prefs| prefs.accounts = false);
    mirador.update(cx, |n, cx| {
        n.open_palette(palette::PaletteMode::Commands, cx);
        let goes = |to: fn(&SidebarRow) -> bool| {
            n.palette_rows
                .iter()
                .any(|r| matches!(&r.run, palette::PaletteRun::Go(row) if to(row)))
        };
        assert!(goes(|row| *row == SidebarRow::Calendar));
        assert!(goes(|row| matches!(row, SidebarRow::Account(_))));
        n.close_palette(cx);
    });

    // Without the slim sidebar it is back, and opens the calendar.
    prefer(&mirador, cx, |prefs| prefs.slim = false);
    assert_eq!(in_sidebar(cx), (1, true));
    let row = A11yTree::of(cx).expect("Button", &name);
    press(cx, &row);
    assert!(shown(cx));
    mirador.update(cx, |n, cx| {
        n.focus_sidebar(cx);
        assert_eq!(
            n.sidebar_now().rows()[n.sidebar_cursor],
            SidebarRow::Calendar
        );
        n.leave_sidebar(cx);
    });
    // And goes with it on again, the calendar still open.
    prefer(&mirador, cx, |prefs| prefs.slim = true);
    assert_eq!(in_sidebar(cx), (0, false));
    assert!(shown(cx));
    assert_eq!(lit(cx), [&*name]);
}

#[test]
fn the_sidebar_and_the_panes_start_right_of_it() {
    use gpui::{Pixels, px};
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    screen_reader_on(cx);
    let near = |a: Pixels, b: f32| (f32::from(a) - f32::from(crate::ui::to_screen(b))).abs() < 0.6;
    // Where the slim sidebar's icons and the sidebar's search field start, and the panes.
    let at = |cx: &mut gpui::VisualTestContext| {
        (
            cx.debug_bounds("rail-mail").map(|b| b.center().x),
            cx.debug_bounds("sidebar-search").map(|b| b.left()),
            mirador.read_with(cx, |n, _| (n.pane_layout(), n.sidebar_width(0.))),
        )
    };
    let (side, list) = mirador.read_with(cx, |n, _| (n.side_w(), n.list_shown()));
    let (mail, search, ((left, end), panes)) = at(cx);
    assert!(near(mail.expect("Mail"), RAIL / 2.), "{mail:?}");
    assert!(near(
        search.expect("the search field"),
        RAIL + SIDEBAR_INSET
    ));
    assert_eq!((left, end, panes), (RAIL + side + list, left, RAIL + side));

    // The sidebar hidden, the slim one stays and the list starts at its edge.
    mirador.update(cx, |n, cx| n.toggle_sidebar(cx));
    past_the_slide(cx);
    let (mail, _, ((left, _), panes)) = at(cx);
    assert!(near(mail.expect("Mail"), RAIL / 2.));
    assert_eq!(panes, RAIL);
    assert_eq!(left, RAIL + mirador.read_with(cx, |n, _| n.list_shown()));

    // Floating in, the sidebar is right of it too, and takes no room from the panes.
    mirador.update(cx, |n, cx| {
        n.peek.show_now();
        cx.notify();
    });
    frames(cx, 2);
    let (_, search, (_, panes)) = at(cx);
    let floats = RAIL + FLOAT_INSET + SIDEBAR_INSET;
    assert!(
        near(search.expect("the search field"), floats),
        "{search:?}"
    );
    assert_eq!(panes, RAIL);
    mirador.update(cx, |n, cx| n.toggle_sidebar(cx));
    past_the_slide(cx);

    // Full view hides both, and both come back after it.
    mirador.update(cx, |n, cx| n.toggle_full_view(cx));
    past_the_slide(cx);
    let (mail, _, ((left, end), panes)) = at(cx);
    assert_eq!((mail, left, end, panes), (None, 0., 0., 0.));
    mirador.update(cx, |n, cx| n.toggle_full_view(cx));
    past_the_slide(cx);
    assert_eq!(at(cx).2.1, RAIL + side);

    // Turned off, everything is where it was before there was one.
    prefer(&mirador, cx, |prefs| prefs.slim = false);
    let (mail, search, (_, panes)) = at(cx);
    assert_eq!((mail, panes), (None, side));
    assert!(near(search.expect("the search field"), SIDEBAR_INSET));

    // The smallest window macOS and Windows allow has room for them all.
    prefer(&mirador, cx, |prefs| prefs.slim = true);
    let least = crate::ui::to_screen(crate::ui::MIN_WINDOW.0);
    cx.simulate_resize(gpui::size(least, px(800.)));
    past_the_slide(cx);
    mirador.read_with(cx, |n, _| assert!(n.sidebar_open && !n.no_split()));
}

#[test]
fn many_accounts_scroll_and_leave_mail_and_the_calendar_in_the_window() {
    use gpui::px;
    let mut app = gpui::TestAppContext::single();
    let (_one, _ids, mirador, cx, _work, _home) = launched_in_spaces(&mut app);
    mirador.update(cx, |n, cx| {
        let first = n.settings.accounts[0].clone();
        for i in 0..20 {
            let mut account = first.clone();
            account.id = format!("{i:016x}");
            account.email = format!("a{i}@work.example");
            n.settings.accounts.push(account);
        }
        cx.notify();
    });
    let tall = crate::ui::to_screen(crate::ui::MIN_WINDOW.1);
    cx.simulate_resize(gpui::size(px(1300.), tall));
    redraw(cx);
    for what in ["rail-add", "rail-mail", "rail-calendar"] {
        let at = cx.debug_bounds(what).expect("an icon");
        assert!(at.bottom() <= tall, "{what} at {at:?}");
        assert!((f32::from(at.size.height - at.size.width)).abs() < 0.6);
    }
}
