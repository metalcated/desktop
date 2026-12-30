//! Without a mouse: Shift+F10 (or a screen reader's Show Menu) opens the menu a right-click
//! opens, at the row; ⌥ and the arrows move the sidebar's rows and nest its labels, as a
//! drag does; the palette and the keys reach the rest.

use super::*;
use crate::app::a11y_tests::{A11yTree, a11y_action, screen_reader_on};
use crate::app::app_tests::{launched_with, server_with};
use crate::app::labels::{LabelSheet, SheetStop as SheetStopKind, Slash};
use crate::app::palette::PaletteRun;
use gpui::VisualTestContext;
use mirador_core::testing::Fake;
use std::sync::Arc;

/// The app on an account with the folders `names` (and one thread in its inbox).
fn with_folders<'a>(
    app: &'a mut gpui::TestAppContext,
    fake: &Arc<Fake>,
    names: &[&str],
) -> (
    crate::app::app_tests::OneApp,
    Entity<Mirador>,
    &'a mut VisualTestContext,
) {
    for name in names {
        mail::Client::create_label(&**fake, name).expect("a folder");
    }
    let (one, _, mirador, cx) = launched_with(app, std::slice::from_ref(fake));
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(1300.)));
    let listed = mail::Client::labels(&**fake).expect("the folders");
    mirador.update(cx, |mirador, cx| {
        mirador.labels = listed;
        cx.notify();
    });
    cx.run_until_parked();
    (one, mirador, cx)
}

fn folder_names(fake: &Fake) -> Vec<String> {
    let labels = mail::Client::labels(fake).expect("the folders");
    let mut names: Vec<String> = labels.into_iter().map(|l| l.name).collect();
    names.sort();
    names
}

/// The folders in the sidebar's order.
fn order(mirador: &Entity<Mirador>, cx: &mut VisualTestContext) -> Vec<String> {
    mirador.read_with(cx, |mirador, _| {
        let views = mirador.sidebar_now().section("labels").into_iter();
        views
            .filter_map(|view| match view {
                View::Label(index) => Some(mirador.labels[index].name.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The label named `name`, as its sidebar row's view.
fn label(mirador: &Entity<Mirador>, cx: &mut VisualTestContext, name: &str) -> View {
    mirador.read_with(cx, |mirador, _| {
        let index = mirador.labels.iter().position(|l| l.name == name);
        View::Label(index.expect("the folder"))
    })
}

/// The keys in the sidebar, on the row of `view`.
fn keys_on(mirador: &Entity<Mirador>, cx: &mut VisualTestContext, view: View) {
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    mirador.update(cx, |mirador, cx| {
        let rows = mirador.sidebar_now().rows();
        mirador.sidebar_cursor = rows
            .iter()
            .position(|r| *r == SidebarRow::Mailbox(view))
            .expect("its row");
        cx.notify();
    });
    cx.run_until_parked();
}

/// The row the sidebar's keys are on.
fn keyed(mirador: &Entity<Mirador>, cx: &mut VisualTestContext) -> Option<SidebarRow> {
    mirador.read_with(cx, |mirador, _| {
        mirador
            .sidebar_now()
            .rows()
            .get(mirador.sidebar_cursor)
            .cloned()
    })
}

/// The menu open, its items, and the one the keys are on.
fn open_menu(
    mirador: &Entity<Mirador>,
    cx: &mut VisualTestContext,
) -> Option<(Menu, Vec<String>, Option<usize>)> {
    cx.update(|_, cx| {
        let mirador = mirador.read(cx);
        let popup = match (&mirador.menu_window, &mirador.menu_inline) {
            (Some(handle), _) => handle.read(cx).ok(),
            (None, Some((view, ..))) => Some(view.read(cx)),
            _ => None,
        }?;
        let items = popup.items.iter().map(|(_, l, _)| l.to_string()).collect();
        Some((popup.menu, items, popup.active))
    })
}

/// The window the open menu takes keys in.
fn menu_keys(mirador: &Entity<Mirador>, cx: &mut VisualTestContext) -> gpui::AnyWindowHandle {
    mirador
        .read_with(cx, |mirador, _| {
            (mirador.menu_window.map(Into::into)).or(mirador.menu_inline.as_ref().map(|m| m.2))
        })
        .expect("the menu opens")
}

#[test]
fn shift_f10_opens_the_open_rows_menu_at_the_row_with_the_keys_on_it() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@example.com", "t1")]);
    mirador.update(cx, |mirador, cx| {
        mirador.selected = 0;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("shift-f10");
    cx.run_until_parked();
    let (menu, _, active) = open_menu(&mirador, cx).expect("the row's menu");
    assert!(menu == Menu::Row(0));
    assert_eq!(active, Some(0), "the keys on its first item");
    // At the row, not at the window's middle.
    let row = placed(Keyed::Row(0)).expect("the row was drawn");
    let at = mirador.read_with(cx, |n, _| n.menu_at);
    assert_eq!(
        at,
        design(gpui::point(row.left() + gpui::px(12.), row.bottom()))
    );
    // The Menu key does the same.
    mirador.update(cx, |n, cx| n.close_menu_window(cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("menu");
    cx.run_until_parked();
    assert!(open_menu(&mirador, cx).is_some_and(|(m, ..)| m == Menu::Row(0)));
}

#[test]
fn a_screen_readers_show_menu_on_a_row_opens_its_menu() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@example.com", "t1")]);
    screen_reader_on(cx);
    let tree = A11yTree::of(cx);
    let row = tree
        .with_role("ListBoxOption")
        .into_iter()
        .next()
        .expect("a row");
    a11y_action(cx, &row, gpui::AccessibleAction::ShowContextMenu);
    cx.run_until_parked();
    assert!(open_menu(&mirador, cx).is_some_and(|(m, ..)| m == Menu::Row(0)));
}

#[test]
fn shift_f10_on_a_folder_opens_its_menu_with_move_up_and_down() {
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@example.com");
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Bank", "Clients", "Tech"]);
    let clients = label(&mirador, cx, "Clients");
    keys_on(&mirador, cx, clients);
    cx.simulate_keystrokes("shift-f10");
    cx.run_until_parked();
    let (menu, items, active) = open_menu(&mirador, cx).expect("the folder's menu");
    let View::Label(index) = clients else {
        unreachable!()
    };
    assert!(menu == Menu::Label(index));
    assert_eq!(active, Some(0));
    assert_eq!(
        items,
        [
            t!("actions-menu-edit"),
            t!("actions-menu-new-folder-inside"),
            t!("actions-menu-move-up"),
            t!("actions-menu-move-down"),
            t!("actions-menu-delete-folder"),
        ]
    );
    // Move down, by the keys: from Edit, three down.
    let keys = menu_keys(&mirador, cx);
    cx.cx.simulate_keystrokes(keys, "down down down enter");
    cx.run_until_parked();
    assert_eq!(order(&mirador, cx), ["Bank", "Tech", "Clients"]);
    // Only here: nothing renamed on the server.
    assert_eq!(folder_names(&fake), ["Bank", "Clients", "Tech"]);
    // At the bottom, Move down is not offered.
    let actions = mirador.read_with(cx, |n, _| n.side_actions(Menu::Label(index)));
    assert!(!actions.contains(&SideAction::MoveDown));
    assert!(actions.contains(&SideAction::MoveUp));
}

#[test]
fn shift_f10_on_an_account_opens_its_colours_and_its_page() {
    let mut app = gpui::TestAppContext::single();
    let servers = [
        server_with("me@example.com", "t1"),
        server_with("work@example.com", "t2"),
    ];
    let (_one, _, mirador, cx) = launched_with(&mut app, &servers);
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    // On the account that is not the one shown.
    let id = mirador.update(cx, |mirador, cx| {
        let id = (mirador.settings.accounts.iter())
            .map(|a| a.id.clone())
            .find(|id| *id != mirador.account_id)
            .expect("the other account");
        let rows = mirador.sidebar_now().rows();
        mirador.sidebar_cursor = rows
            .iter()
            .position(|r| *r == SidebarRow::Account(id.clone()))
            .expect("its row");
        cx.notify();
        id
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("shift-f10");
    cx.run_until_parked();
    let (menu, items, active) = open_menu(&mirador, cx).expect("the account's menu");
    assert!(menu == Menu::Account);
    assert_eq!(active, Some(0));
    assert_eq!(
        items,
        [t!("settings-account-color"), t!("settings-account-edit")]
    );
    // At its row, not at the window's middle.
    let row = placed(Keyed::Account(crate::glide::key_of(&id))).expect("the row was drawn");
    assert_eq!(
        mirador.read_with(cx, |n, _| n.menu_at),
        design(gpui::point(row.left() + gpui::px(12.), row.bottom()))
    );
    // → takes the first colour, for that account alone, and the menu stays open.
    let keys = menu_keys(&mirador, cx);
    cx.cx.simulate_keystrokes(keys, "right");
    cx.run_until_parked();
    let first = mirador_core::label_colors::PALETTE[0].1;
    mirador.read_with(cx, |n, _| {
        for account in &n.settings.accounts {
            let picked = (account.id == id).then_some(first);
            assert_eq!(account.color.as_deref(), picked, "{}", account.id);
        }
    });
    assert!(open_menu(&mirador, cx).is_some());
    // ← gives the automatic one back.
    cx.cx.simulate_keystrokes(keys, "left");
    cx.run_until_parked();
    mirador.read_with(cx, |n, _| {
        assert!(n.settings.accounts.iter().all(|a| a.color.is_none()));
    });
    // Edit account opens Settings.
    cx.cx.simulate_keystrokes(keys, "down enter");
    cx.run_until_parked();
    assert!(open_menu(&mirador, cx).is_none());
    assert!(mirador.read_with(cx, |n, _| n.settings_window.is_some()));
}

#[test]
fn an_accounts_ring_is_its_bars_colour_and_shows_only_with_account_colors_on() {
    let mut app = gpui::TestAppContext::single();
    let servers = [
        server_with("me@example.com", "t1"),
        server_with("work@example.com", "t2"),
    ];
    let (_one, _, mirador, cx) = launched_with(&mut app, &servers);
    mirador.update(cx, |n, cx| {
        let ids: Vec<String> = n.settings.accounts.iter().map(|a| a.id.clone()).collect();
        n.look.account_colors = false;
        assert_eq!(n.account_ring(&ids[0]), None);
        n.look.account_colors = true;
        let automatic = n.account_ring(&ids[0]);
        assert!(automatic.is_some() && automatic != n.account_ring(&ids[1]));
        n.set_account_color(&ids[0], Some("#a479e2"), cx);
        assert_eq!(n.account_ring(&ids[0]), crate::theme::hex_color("#a479e2"));
    });
}

#[test]
fn settings_shows_an_accounts_chosen_colour_even_with_account_colors_off() {
    let mut app = gpui::TestAppContext::single();
    let servers = [
        server_with("me@example.com", "t1"),
        server_with("work@example.com", "t2"),
    ];
    let (_one, _, mirador, cx) = launched_with(&mut app, &servers);
    mirador.update(cx, |n, cx| {
        let ids: Vec<String> = n.settings.accounts.iter().map(|a| a.id.clone()).collect();
        n.set_account_color(&ids[0], Some("#a479e2"), cx);
        n.look.account_colors = false;
        let purple = crate::theme::hex_color("#a479e2");
        assert_eq!(n.account_settings_ring(&ids[0]), purple);
        assert_eq!(n.account_settings_ring(&ids[1]), None);
        n.look.account_colors = true;
        assert_eq!(n.account_settings_ring(&ids[0]), purple);
        assert_eq!(n.account_settings_ring(&ids[1]), n.account_ring(&ids[1]));
        n.set_account_color(&ids[0], None, cx);
        n.look.account_colors = false;
        assert_eq!(n.account_settings_ring(&ids[0]), None);
    });
}

#[test]
fn alt_arrows_move_a_folder_and_the_keys_go_with_it() {
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@example.com");
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Bank", "Clients", "Tech"]);
    let tech = label(&mirador, cx, "Tech");
    keys_on(&mirador, cx, tech);
    cx.simulate_keystrokes("alt-up");
    cx.run_until_parked();
    assert_eq!(order(&mirador, cx), ["Bank", "Tech", "Clients"]);
    assert_eq!(keyed(&mirador, cx), Some(SidebarRow::Mailbox(tech)));
    cx.simulate_keystrokes("alt-up");
    cx.simulate_keystrokes("alt-up");
    cx.run_until_parked();
    assert_eq!(
        order(&mirador, cx),
        ["Tech", "Bank", "Clients"],
        "stops at the top"
    );
    cx.simulate_keystrokes("alt-down");
    cx.run_until_parked();
    assert_eq!(order(&mirador, cx), ["Bank", "Tech", "Clients"]);
    assert_eq!(folder_names(&fake), ["Bank", "Clients", "Tech"]);
}

#[test]
fn alt_right_nests_a_folder_in_the_one_above_and_alt_left_takes_it_out() {
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@example.com");
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Bank", "Clients", "Tech"]);
    let tech = label(&mirador, cx, "Tech");
    keys_on(&mirador, cx, tech);
    cx.simulate_keystrokes("alt-right");
    cx.run_until_parked();
    assert_eq!(folder_names(&fake), ["Bank", "Clients", "Clients/Tech"]);
    // Where it is now, the keys on it.
    let nested = label(&mirador, cx, "Clients/Tech");
    keys_on(&mirador, cx, nested);
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(folder_names(&fake), ["Bank", "Clients", "Tech"]);
    // At the top, ⌥← has nowhere to take it.
    let tech = label(&mirador, cx, "Tech");
    keys_on(&mirador, cx, tech);
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(folder_names(&fake), ["Bank", "Clients", "Tech"]);
}

#[test]
fn alt_arrows_move_a_mailbox_in_its_section() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@example.com", "t1")]);
    let section = |cx: &mut VisualTestContext| {
        mirador.read_with(cx, |n, _| n.sidebar_now().section("mailbox"))
    };
    let before = section(cx);
    let (first, second) = (before[0], before[1]);
    keys_on(&mirador, cx, first);
    cx.simulate_keystrokes("alt-down");
    cx.run_until_parked();
    let after = section(cx);
    assert!(after[0] == second && after[1] == first);
    assert_eq!(keyed(&mirador, cx), Some(SidebarRow::Mailbox(first)));
    // Its menu has Move up now, and Move down.
    let actions = mirador.read_with(cx, |n, _| n.side_actions(Menu::Mailbox(first)));
    assert!(actions.contains(&SideAction::MoveUp) && actions.contains(&SideAction::MoveDown));
}

#[test]
fn the_alt_arrows_do_nothing_in_the_list() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@example.com", "t1")]);
    let before = mirador.read_with(cx, |n, _| n.settings.sidebar_order.clone());
    cx.simulate_keystrokes("alt-up alt-down");
    cx.run_until_parked();
    assert_eq!(
        mirador.read_with(cx, |n, _| n.settings.sidebar_order.clone()),
        before
    );
}

#[test]
fn shift_u_shows_unread_only_and_all_again() {
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@example.com");
    fake.add(Fake::thread("t1", &["INBOX", "UNREAD"], 1_000));
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    let unread_only = |cx: &mut VisualTestContext| mirador.read_with(cx, |n, _| n.unread_only);
    assert!(!unread_only(cx));
    cx.simulate_keystrokes("shift-u");
    cx.run_until_parked();
    assert!(unread_only(cx));
    cx.simulate_keystrokes("shift-u");
    cx.run_until_parked();
    assert!(!unread_only(cx));
}

#[test]
fn the_last_unread_thread_read_stays_listed_under_unread_until_it_goes() {
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@example.com");
    fake.add(Fake::thread("t1", &["INBOX", "UNREAD"], 2_000));
    fake.add(Fake::thread("t2", &["INBOX"], 1_000));
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    let unread_only = |cx: &mut VisualTestContext| mirador.read_with(cx, |n, _| n.unread_only);
    cx.simulate_keystrokes("shift-u");
    cx.run_until_parked();
    mirador.update(cx, |n, cx| n.open_selected(cx));
    cx.run_until_parked();
    // Read as it is opened: nothing unread is left, and it is still the one listed.
    mirador.update(cx, |n, cx| {
        for mail in &mut n.mails {
            mail.unread = false;
        }
        n.counts.clear();
        cx.notify();
    });
    cx.run_until_parked();
    assert!(unread_only(cx));
    mirador.read_with(cx, |n, _| {
        let listed: Vec<_> = n.visible().iter().map(|&i| n.mails[i].id.clone()).collect();
        assert_eq!(listed, [Some("t1".to_string())]);
    });
    // Nothing open any more, as in a mailbox just shown: back to All.
    mirador.update(cx, |n, cx| {
        n.reader_idle = true;
        n.list_cursor = false;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!unread_only(cx));
}

#[test]
fn the_palette_offers_the_menu_the_unread_filter_and_the_open_labels_edit_and_delete() {
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@example.com");
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Bank"]);
    let bank = label(&mirador, cx, "Bank");
    mirador.update(cx, |n, cx| n.select_mailbox(bank, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("secondary-k");
    cx.run_until_parked();
    let runs: Vec<PaletteRun> = mirador.read_with(cx, |n, _| {
        n.palette_rows.iter().map(|r| r.run.clone()).collect()
    });
    assert!(runs.contains(&PaletteRun::Command("unread-only")));
    assert!(runs.contains(&PaletteRun::LabelAction(SideAction::Edit)));
    assert!(runs.contains(&PaletteRun::LabelAction(SideAction::Delete)));
    // Edit opens the folder's sheet, as its menu's Edit does.
    mirador.update(cx, |n, cx| {
        let words = t!("labels-edit-folder").to_string();
        n.palette_input
            .update(cx, |input, cx| input.set(words, usize::MAX, cx));
        n.palette_changed(cx);
    });
    cx.run_until_parked();
    let first = mirador.read_with(cx, |n, _| n.palette_rows.first().map(|r| r.run.clone()));
    assert_eq!(first, Some(PaletteRun::LabelAction(SideAction::Edit)));
    // As Return on it does.
    mirador.update(cx, |n, cx| n.run_palette(cx));
    cx.run_until_parked();
    let View::Label(index) = bank else {
        unreachable!()
    };
    let id = mirador.read_with(cx, |n, _| n.labels[index].id.clone());
    assert!(mirador.read_with(
        cx,
        |n, _| matches!(&n.label_sheet, LabelSheet::Edit(e) if *e == id)
    ));
}

#[test]
fn every_new_key_is_in_the_table_and_the_palette_runs_the_context_menu() {
    for id in [
        "context-menu",
        "unread-only",
        "discard-draft",
        "sidebar-move-up",
        "sidebar-move-down",
        "sidebar-nest",
        "sidebar-unnest",
    ] {
        let shortcut = crate::shortcuts::find(id).expect(id);
        assert!(!shortcut.defaults.is_empty(), "{id} has keys");
        assert!(!shortcut.name().is_empty(), "{id} has a name");
    }
    let keys = crate::shortcuts::find("context-menu").unwrap().defaults;
    // Not ⌃↩ on a Mac either: that is Send's there.
    assert_eq!(keys, ["shift-f10", "menu"]);
}

#[test]
fn discard_draft_closes_the_composer_as_its_button_does() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@example.com", "t1")]);
    cx.simulate_keystrokes("c");
    cx.run_until_parked();
    assert!(mirador.read_with(cx, |n, _| n.compose.is_some()));
    cx.simulate_keystrokes("secondary-shift-backspace");
    cx.run_until_parked();
    assert!(mirador.read_with(cx, |n, _| n.compose.is_none()));
}

#[test]
fn tab_stops_on_the_toolbar_the_files_and_the_footer() {
    use crate::app::composer::{Places, Stop};
    let places = Places {
        toolbar: true,
        files: true,
        footer: true,
        ..Default::default()
    };
    let mut walk = vec![Stop::To];
    loop {
        let next = walk[walk.len() - 1].step(places, true, 1);
        if next == Stop::To {
            break;
        }
        walk.push(next);
    }
    assert_eq!(
        walk,
        [
            Stop::To,
            Stop::Subject,
            Stop::Toolbar,
            Stop::Body,
            Stop::Files,
            Stop::Footer
        ]
    );
    // Shift-Tab from To: the footer, round the end.
    assert_eq!(Stop::To.step(places, true, -1), Stop::Footer);
    // Return and the arrows go field to field, past the rows of buttons.
    assert_eq!(Stop::Subject.step(places, false, 1), Stop::Body);
}

#[test]
fn the_composers_footer_is_a_tab_stop_whose_arrows_and_return_press_its_buttons() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@example.com", "t1")]);
    cx.simulate_keystrokes("c");
    cx.run_until_parked();
    // Shift-Tab from To, where a new message starts: round to the footer's first button.
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    let on = |cx: &mut VisualTestContext, key: usize| {
        cx.update(|window, cx| {
            let n = mirador.read(cx);
            let composer = n.compose.as_ref().expect("the composer");
            composer
                .bars
                .handle_of(crate::app::composer::Bar::Footer, key)
                .is_some_and(|h| h.is_focused(window))
        })
    };
    assert!(on(cx, 4), "the keys on Templates");
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert!(on(cx, 0), "→ goes to Attach");
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert!(on(cx, 1), "→ goes to Discard");
    cx.simulate_keystrokes("left left left");
    cx.run_until_parked();
    assert!(on(cx, 3), "← from the first goes round to Send");
    cx.simulate_keystrokes("right right right");
    cx.run_until_parked();
    // Return presses Discard, as a click does (on its release).
    cx.simulate_keystrokes("enter");
    cx.update(|window, cx| {
        let up = gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").expect("a key"),
        };
        window.dispatch_event(gpui::PlatformInput::KeyUp(up), cx);
    });
    cx.run_until_parked();
    assert!(mirador.read_with(cx, |n, _| n.compose.is_none()));
}

/// Return pressed and let go on what has the keys (GPUI clicks a focused control then).
fn press_return(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.update(|window, cx| {
        let up = gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").expect("a key"),
        };
        window.dispatch_event(gpui::PlatformInput::KeyUp(up), cx);
    });
    cx.run_until_parked();
}

#[test]
fn the_label_sheet_nests_and_colours_a_folder_from_the_keyboard() {
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@example.com");
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Bank", "Tech"]);
    let View::Label(tech) = label(&mirador, cx, "Tech") else {
        unreachable!()
    };
    mirador.update(cx, |n, cx| n.open_edit_label(tech, cx));
    cx.run_until_parked();
    let focused = |cx: &mut VisualTestContext, stop: SheetStopKind| {
        cx.update(|window, cx| {
            mirador
                .read(cx)
                .label_stops
                .handle(stop, cx)
                .is_focused(window)
        })
    };
    // From the name, Tab goes to Nest under; ↓ picks the first label it can go in.
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert!(focused(cx, SheetStopKind::Nest));
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let (parent, picking) = mirador.read_with(cx, |n, _| (n.label_parent.clone(), n.label_picking));
    assert_eq!(parent.as_deref(), Some("Bank"));
    assert!(picking, "its list shows");
    // Then the colours: → picks the first.
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert!(focused(cx, SheetStopKind::Color));
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    let first = mirador_core::label_colors::PALETTE[0].1;
    assert_eq!(
        mirador
            .read_with(cx, |n, _| n.label_color.clone())
            .as_deref(),
        Some(first)
    );
    // Cancel, then Save, pressed with Return.
    cx.simulate_keystrokes("tab tab");
    cx.run_until_parked();
    assert!(focused(cx, SheetStopKind::Create));
    press_return(cx);
    assert_eq!(folder_names(&fake), ["Bank", "Bank/Tech"]);
    // Shift-Tab goes back round, from the name to Save.
    mirador.update(cx, |n, cx| n.open_edit_label(0, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    assert!(focused(cx, SheetStopKind::Create));
}

#[test]
fn a_filter_follows_the_folder_it_moves_to_when_that_is_renamed() {
    use mirador_core::filters::{self, Filter};
    let mut app = gpui::TestAppContext::single();
    let fake = Fake::new("me@example.com");
    fake.folders
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Bank", "Orders", "Orders/Shipped"]);
    // Folders whose ids are their names, as over IMAP.
    let id = |cx: &mut VisualTestContext, name: &str| {
        mirador.read_with(cx, |n, _| {
            let label = n.labels.iter().find(|l| l.name == name);
            label.map(|l| l.id.clone()).expect("the folder")
        })
    };
    let store = mirador
        .read_with(cx, |n, _| n.store_of(&n.account_id))
        .expect("its store");
    for (query, place) in [("from:shop", "Orders/Shipped"), ("in:orders cat", "Bank")] {
        let filter = Filter {
            query: query.into(),
            move_to: Some(id(cx, place)),
            ..Filter::default()
        };
        filters::save(&store, filter).expect("saved");
    }
    let rename = |cx: &mut VisualTestContext, old: &str, new: &str| {
        let id = id(cx, old);
        mirador.update(cx, |n, cx| {
            let labels = vec![(n.account_id.clone(), id)];
            n.edit_label(labels, old.into(), new.into(), None, true, cx)
        });
        cx.run_until_parked();
    };
    rename(cx, "Orders", "Bank/Bought");
    let now = |cx: &mut VisualTestContext| {
        let list = filters::list(&store);
        let each = list.iter().map(|f| {
            mirador.read_with(cx, |n, _| {
                let place = f.places().next().expect("a folder");
                let label = n.labels.iter().find(|l| l.id == place);
                (f.query.clone(), label.map(|l| l.name.clone()))
            })
        });
        each.collect::<Vec<_>>()
    };
    let is = |query: &str, place: &str| (query.to_string(), Some(place.to_string()));
    assert_eq!(
        now(cx),
        [
            is("from:shop", "Bank/Bought/Shipped"),
            is("in:Bank/Bought cat", "Bank")
        ]
    );
    // Undo puts the folder back, and they go back with it.
    mirador.update(cx, |n, cx| {
        let nested = n.undo_nested.take().expect("undo is offered");
        n.undo_nest(nested, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        now(cx),
        [
            is("from:shop", "Orders/Shipped"),
            is("in:Orders cat", "Bank")
        ]
    );
}

/// The label sheet's name field with `name` typed in it.
fn type_name(mirador: &Entity<Mirador>, cx: &mut VisualTestContext, name: &str) {
    let input = mirador
        .read_with(cx, |n, _| n.new_label.clone())
        .expect("the label sheet is open");
    cx.update(|_, cx| {
        input.update(cx, |input, cx| {
            input.set(name.into(), usize::MAX, cx);
            cx.emit(InputEvent::Changed);
        })
    });
    cx.run_until_parked();
}

/// What a "/" typed in the label sheet does, as it says.
fn slash(mirador: &Entity<Mirador>, cx: &mut VisualTestContext) -> Option<Slash> {
    mirador.read_with(cx, |n, cx| n.slash_typed(cx))
}

/// The inbox takes folders inside it, as most IMAP servers' does.
fn takes_folders_in_the_inbox(fake: &Fake) {
    fake.inbox_takes_folders
        .store(true, std::sync::atomic::Ordering::SeqCst);
}

#[test]
fn the_inboxs_menu_makes_the_first_folder_inside_it() {
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@example.com", "t1");
    takes_folders_in_the_inbox(&fake);
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Work"]);
    keys_on(&mirador, cx, View::Inbox);
    cx.simulate_keystrokes("shift-f10");
    cx.run_until_parked();
    let (menu, items, _) = open_menu(&mirador, cx).expect("the inbox's menu");
    assert!(menu == Menu::Mailbox(View::Inbox));
    assert_eq!(items[0], t!("actions-menu-new-folder-inside"));
    let keys = menu_keys(&mirador, cx);
    cx.cx.simulate_keystrokes(keys, "enter");
    cx.run_until_parked();
    // Inside the inbox already: a name and Return, nothing to pick.
    let parent = mirador.read_with(cx, |n, _| n.label_parent.clone());
    assert_eq!(parent.as_deref(), Some("INBOX"));
    cx.simulate_input("Receipts");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(mirador.read_with(cx, |n, _| n.new_label.is_none()));
    assert_eq!(folder_names(&fake), ["INBOX/Receipts", "Work"]);
    // Under the Inbox row, by its own name, as the notice says it.
    let receipts = label(&mirador, cx, "INBOX/Receipts");
    let (row, notice) = mirador.read_with(cx, |n, _| {
        let bar = n.sidebar_now();
        assert!(bar.inbox_holds().is_some());
        let row = bar
            .label_rows()
            .into_iter()
            .find(|r| r.label.view == receipts);
        (row.expect("its row"), n.notice.clone())
    });
    assert!(row.label.inbox && row.label.name == "Receipts");
    assert_eq!(notice, Some(t!("labels-created", name = "Receipts")));

    // Renamed there, it stays there; and it can be deleted.
    let index = mirador.read_with(cx, |n, _| {
        n.labels.iter().position(|l| l.name == "INBOX/Receipts")
    });
    mirador.update(cx, |n, cx| n.open_edit_label(index.unwrap(), cx));
    cx.run_until_parked();
    type_name(&mirador, cx, "Bills");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(folder_names(&fake), ["INBOX/Bills", "Work"]);
    let id = mirador.read_with(cx, |n, _| {
        let bills = n.labels.iter().find(|l| l.name == "INBOX/Bills");
        bills.expect("renamed here too").id.clone()
    });
    mirador.update(cx, |n, cx| n.delete_label(id, cx));
    cx.run_until_parked();
    assert_eq!(folder_names(&fake), ["Work"]);
}

#[test]
fn the_inboxs_menu_has_no_new_folder_where_the_server_takes_none() {
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@example.com", "t1");
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Work"]);
    let offered = |cx: &mut VisualTestContext, view: View| {
        mirador.read_with(cx, |n, _| {
            n.side_actions(Menu::Mailbox(view))
                .contains(&SideAction::NewInside)
        })
    };
    assert!(!offered(cx, View::Inbox));
    takes_folders_in_the_inbox(&fake);
    assert!(offered(cx, View::Inbox));
    assert!(!offered(cx, View::Sent), "only the inbox");
    // Folders there already are the server's word for it, spelled its way.
    fake.inbox_takes_folders
        .store(false, std::sync::atomic::Ordering::SeqCst);
    mirador.update(cx, |n, _| {
        n.labels.push(mail::Label::new("f1", "Inbox/Trips"));
        assert_eq!(n.inbox_parent(&n.account_id).as_deref(), Some("Inbox"));
    });
    assert!(offered(cx, View::Inbox));
}

#[test]
fn nest_under_offers_the_inbox_before_any_folder_is_in_it() {
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@example.com", "t1");
    takes_folders_in_the_inbox(&fake);
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Work", "Work/Taxes"]);
    let work = mirador.read_with(cx, |n, _| n.labels.iter().position(|l| l.name == "Work"));
    mirador.update(cx, |n, cx| n.open_edit_label(work.unwrap(), cx));
    cx.run_until_parked();
    // ↓ on Nest under: from No parent folder to the first, the inbox.
    mirador.update(cx, |n, cx| n.sheet_arrow(SheetStopKind::Nest, 1, cx));
    cx.run_until_parked();
    let parent = mirador.read_with(cx, |n, _| n.label_parent.clone());
    assert_eq!(parent.as_deref(), Some("INBOX"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(folder_names(&fake).contains(&"INBOX/Work".to_string()));
}

#[test]
fn a_slash_that_would_put_a_folder_inside_itself_is_said_and_never_sent() {
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@example.com", "t1");
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Orders"]);
    mirador.update(cx, |n, cx| n.open_edit_label(0, cx));
    cx.run_until_parked();
    screen_reader_on(cx);
    assert_eq!(slash(&mirador, cx), None);
    type_name(&mirador, cx, "Orders/Shipped");
    assert_eq!(slash(&mirador, cx), Some(Slash::Itself));
    let tree = A11yTree::of(cx);
    tree.expect("Status", &t!("labels-slash-folder"));
    assert!(tree.expect("Button", &t!("labels-save")).disabled());
    // Return does nothing: the sheet stays, with what was typed.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(mirador.read_with(cx, |n, _| n.new_label.is_some() && n.notice.is_none()));
    assert_eq!(folder_names(&fake), ["Orders"]);
    // The slash that only looks the same: one folder, by that name.
    let name = "Orders\u{2215}Shipped";
    let offer = tree.expect("Button", &t!("labels-slash-look-alike", name = name));
    crate::app::a11y_tests::press(cx, &offer);
    cx.run_until_parked();
    assert_eq!(slash(&mirador, cx), None);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(mirador.read_with(cx, |n, _| n.new_label.is_none()));
    assert_eq!(folder_names(&fake), [name]);
    // Found by the slash the keyboard has.
    let found = crate::app::labels::search_fold(name);
    assert_eq!(found, "orders/shipped");
}

#[test]
fn a_slash_in_a_new_folders_name_says_where_it_goes_and_still_nests() {
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@example.com", "t1");
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Orders"]);
    mirador.update(cx, |n, cx| {
        n.open_label_sheet(LabelSheet::New { apply: false }, cx)
    });
    cx.run_until_parked();
    type_name(&mirador, cx, "Orders/Shipped");
    let nests = Slash::Nests {
        name: "Shipped".into(),
        parent: "Orders".into(),
    };
    assert_eq!(slash(&mirador, cx), Some(nests));
    // One at an end is no part of the name (`create_label`).
    type_name(&mirador, cx, "Orders/");
    assert_eq!(slash(&mirador, cx), None);
    type_name(&mirador, cx, "Orders/Shipped");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(folder_names(&fake), ["Orders", "Orders/Shipped"]);
}

#[test]
fn a_folder_kept_as_it_is_says_nothing_of_the_slash_it_has() {
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@example.com", "t1");
    // Its parent is no folder here, so its whole name is its own.
    let (_one, mirador, cx) = with_folders(&mut app, &fake, &["Clients/Acme"]);
    mirador.update(cx, |n, cx| n.open_edit_label(0, cx));
    cx.run_until_parked();
    assert_eq!(slash(&mirador, cx), None);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(folder_names(&fake), ["Clients/Acme"]);
}
