//! The Settings window as a screen reader is handed it (`a11y_tests`): its sections as
//! tabs, each page's title and groups as headings, and every control named by its row with
//! its state (a switch on or off, the option picked, a list's value, the text size).

use super::*;
use crate::app::a11y_tests::{A11yTree, a11y_action, out_of_view, press, redraw, screen_reader_on};
use crate::app::app_tests::{launched_with, server_with};
use gpui::{VisualTestContext, WindowHandle};

/// ⌘, in the app's window: the Settings window, a screen reader connected to it.
fn open_settings(
    mirador: &Entity<Mirador>,
    cx: &mut VisualTestContext,
) -> (WindowHandle<SettingsWindow>, VisualTestContext) {
    cx.simulate_keystrokes("secondary-,");
    cx.run_until_parked();
    let settings = mirador
        .read_with(cx, |mirador, _| mirador.settings_window)
        .expect("the Settings window opens");
    let mut scx = VisualTestContext::from_window(settings.into(), &cx.cx);
    screen_reader_on(&mut scx);
    (settings, scx)
}

/// The section `tab` shown, and drawn again.
fn show(settings: WindowHandle<SettingsWindow>, scx: &mut VisualTestContext, tab: Tab) {
    settings
        .update(scx, |s, _, cx| s.show(tab, None, cx))
        .expect("the Settings window is open");
    redraw(scx);
}

#[test]
fn the_sections_are_tabs_and_each_page_has_its_title_as_a_heading() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_settings(&mirador, cx);
    let tree = A11yTree::of(&mut scx);
    let list = tree.expect("TabList", &t!("settings-sections-a11y"));
    let tabs = tree.children(&list);
    assert_eq!(tabs.len(), Tab::DRAWN.len(), "{}", tree.dump());
    assert!(tabs.iter().all(|tab| tab.role() == "Tab"));
    let general = tree.expect("Tab", &Tab::General.label());
    assert_eq!(general.selected(), Some(true));
    assert_eq!(general.position_in_set(), Some(1));
    assert_eq!(general.size_of_set(), Some(Tab::DRAWN.len() as u64));
    assert_eq!(
        tree.expect("Tab", &Tab::Appearance.label()).selected(),
        Some(false)
    );
    // A tab is pressed as a click is.
    assert!(
        general.actions().contains(&"Click"),
        "{:?}",
        general.actions()
    );
    let title = tree.expect("Heading", &Tab::General.label());
    assert_eq!(title.level(), Some(1));
    tree.expect("TabPanel", &Tab::General.label());

    show(settings, &mut scx, Tab::Appearance);
    let tree = A11yTree::of(&mut scx);
    assert_eq!(
        tree.expect("Tab", &Tab::Appearance.label()).selected(),
        Some(true)
    );
    assert_eq!(
        tree.expect("Heading", &Tab::Appearance.label()).level(),
        Some(1)
    );
    // A group's title is a heading under it.
    assert_eq!(
        tree.expect("Heading", &t!("settings-theme")).level(),
        Some(2)
    );

    // About: the version is a status, said politely as it changes.
    show(settings, &mut scx, Tab::About);
    let tree = A11yTree::of(&mut scx);
    let version = tree
        .with_role("Status")
        .into_iter()
        .find(|n| n.element_id().as_deref() == Some("about-version"))
        .unwrap_or_else(|| panic!("no version status:\n{}", tree.dump()));
    assert_eq!(version.live(), Some("Polite"));
}

#[test]
fn a_switch_is_named_by_its_row_and_says_when_it_flips() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_settings(&mirador, cx);
    show(settings, &mut scx, Tab::Appearance);
    let on = mirador.read_with(cx, |n, _| n.settings.conversations);
    let state = |on: bool| if on { "True" } else { "False" };
    let tree = A11yTree::of(&mut scx);
    let switch = tree.expect("Switch", &t!("settings-conversations"));
    assert_eq!(switch.toggled(), Some(state(on)));
    assert_eq!(
        switch.description(),
        Some(t!("settings-conversations-detail").as_ref())
    );
    assert!(
        switch.actions().contains(&"Click"),
        "{:?}",
        switch.actions()
    );

    // A screen reader's press flips it, and says so.
    press(&mut scx, &switch);
    redraw(&mut scx);
    assert_eq!(mirador.read_with(cx, |n, _| n.settings.conversations), !on);
    let tree = A11yTree::of(&mut scx);
    assert_eq!(
        tree.expect("Switch", &t!("settings-conversations"))
            .toggled(),
        Some(state(!on))
    );
}

#[test]
fn greyed_controls_say_they_are_unavailable() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_settings(&mirador, cx);
    show(settings, &mut scx, Tab::Notifications);
    let tree = A11yTree::of(&mut scx);
    assert!(!tree.expect("Switch", &t!("settings-sound")).disabled());
    // Notifications off: the sound belongs to a notification, so it is greyed.
    press(&mut scx, &tree.expect("Switch", &t!("settings-notify")));
    redraw(&mut scx);
    assert!(!mirador.read_with(cx, |n, _| n.settings.notifications));
    let tree = A11yTree::of(&mut scx);
    assert!(tree.expect("Switch", &t!("settings-sound")).disabled());
    let about = tree.expect("RadioGroup", &t!("settings-notify-about"));
    assert!(about.disabled(), "{}", tree.dump());
}

#[test]
fn a_signature_picture_on_the_local_network_says_why_it_is_missing() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_settings(&mirador, cx);
    show(settings, &mut scx, Tab::Composing);
    let hint = |scx: &mut VisualTestContext, html: &str| {
        settings
            .update(scx, |s, _, cx| {
                s.new_signature(cx);
                let id = s.sig_editing(cx).expect("a signature").id;
                s.change_signature(&id, cx, |s| s.html = html.to_string());
                s.sig_mode = SigMode::Preview;
                cx.notify();
            })
            .expect("the Settings window is open");
        redraw(scx);
        // The download is refused in the background, then the Preview is drawn again.
        redraw(scx);
        let tree = A11yTree::of(scx);
        let hint = tree.by_element_id("sig-hint").expect("the hint is drawn");
        hint.label().expect("the hint has words").to_string()
    };
    assert_eq!(
        hint(&mut scx, "<p>Mira</p>"),
        t!("settings-signature-preview-hint").as_ref()
    );
    // Refused before anything is asked: this computer.
    let logo = r#"<p>Mira</p><p><img src="https://localhost/logo.png"></p>"#;
    assert_eq!(
        hint(&mut scx, logo),
        t!("settings-signature-image-private").as_ref()
    );
}

#[test]
fn choices_are_radio_groups_and_lists_say_what_is_picked() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_settings(&mirador, cx);
    let tree = A11yTree::of(&mut scx);
    // General › Language: a pop-up list, the language picked its value.
    let language = tree.expect("ComboBox", &t!("settings-language"));
    assert_eq!(
        language.value(),
        Some(t!("settings-language-system").as_ref())
    );
    assert_eq!(language.expanded(), Some(false));
    assert_eq!(
        language.description(),
        Some(t!("settings-language-detail").as_ref())
    );
    // Pressed, its list opens under it: expanded. Pressed again, it closes.
    press(&mut scx, &language);
    redraw(&mut scx);
    assert!(
        settings
            .read_with(&scx, |s, _| s.sig_picker.is_some())
            .unwrap()
    );
    let tree = A11yTree::of(&mut scx);
    let language = tree.expect("ComboBox", &t!("settings-language"));
    assert_eq!(language.expanded(), Some(true));
    press(&mut scx, &language);
    redraw(&mut scx);
    assert!(
        settings
            .read_with(&scx, |s, _| s.sig_picker.is_none())
            .unwrap()
    );

    // Appearance › Theme: pictures to pick from, one of them picked.
    show(settings, &mut scx, Tab::Appearance);
    let tree = A11yTree::of(&mut scx);
    let group = tree.expect("RadioGroup", &t!("settings-theme"));
    let options = tree.children(&group);
    assert!(
        options.iter().all(|o| o.role() == "RadioButton"),
        "{}",
        tree.dump()
    );
    let picked: Vec<_> = options
        .iter()
        .filter(|o| o.toggled() == Some("True"))
        .collect();
    assert_eq!(picked.len(), 1, "{}", tree.dump());
    assert_eq!(picked[0].selected(), Some(true));
    assert_eq!(picked[0].size_of_set(), Some(options.len() as u64));

    // Mail text size: a slider, by name and by step.
    let slider = tree.expect("Slider", &t!("settings-text-size"));
    let size = mirador.read_with(cx, |n, _| n.settings.reader_text);
    assert_eq!(slider.numeric_value(), Some(size.index() as f64));
    assert_eq!(
        slider.value(),
        Some(super::super::text_size::size_name(size).as_ref())
    );
    let actions = slider.actions();
    assert!(
        actions.contains(&"Increment") && actions.contains(&"Decrement"),
        "{actions:?}"
    );
}

/// A screen reader presses a control wherever the page is scrolled: a switch and a key
/// button far down their pages, below the window, act as a click on them would.
#[test]
fn controls_scrolled_out_of_view_are_pressed_where_they_are() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_settings(&mirador, cx);

    // Appearance › Show conversations.
    show(settings, &mut scx, Tab::Appearance);
    let on = mirador.read_with(cx, |n, _| n.settings.conversations);
    let tree = A11yTree::of(&mut scx);
    let switch = tree.expect("Switch", &t!("settings-conversations"));
    assert!(out_of_view(&mut scx, &switch), "{:?}", switch.bounds());
    press(&mut scx, &switch);
    assert_eq!(mirador.read_with(cx, |n, _| n.settings.conversations), !on);

    // Shortcuts: the last action's keys, pressed, wait for new ones.
    show(settings, &mut scx, Tab::Shortcuts);
    let tree = A11yTree::of(&mut scx);
    let keys = tree
        .with_role("Button")
        .into_iter()
        .filter(|n| n.element_id().is_some_and(|id| id.contains("sc-keys")))
        .max_by(|a, b| a.bounds().unwrap()[1].total_cmp(&b.bounds().unwrap()[1]))
        .unwrap_or_else(|| panic!("no key buttons:\n{}", tree.dump()));
    assert!(out_of_view(&mut scx, &keys), "{:?}", keys.bounds());
    let name = keys.label().expect("named by its action").to_string();
    press(&mut scx, &keys);
    let recording = settings
        .read_with(&scx, |s, _| s.record.as_ref().map(|r| r.id))
        .unwrap()
        .expect("recording a key");
    let shortcut = crate::shortcuts::find(recording).expect("a shortcut");
    assert_eq!(shortcut.name().as_ref(), name);
}

/// Settings › Diagnostics on the sample report, a screen reader connected, the log and the
/// accounts shown.
fn open_diagnostics(
    mirador: &Entity<Mirador>,
    cx: &mut VisualTestContext,
) -> (WindowHandle<SettingsWindow>, VisualTestContext) {
    let (settings, mut scx) = open_settings(mirador, cx);
    settings
        .update(&mut scx, |s, _, cx| {
            s.diagnostics_sample = true;
            s.diagnostics_log = true;
            s.diagnostics_accounts = true;
            s.show(Tab::Diagnostics, None, cx);
        })
        .expect("the Settings window is open");
    redraw(&mut scx);
    (settings, scx)
}

/// The summary's facts are a list, each named by what it is with its value; each account
/// an item named by its kind, its state and what is kept said after; the log a log whose
/// lines are read as text.
#[test]
fn diagnostics_reads_its_facts_accounts_and_log() {
    use super::super::diagnostics::Facts;
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (_settings, mut scx) = open_diagnostics(&mirador, cx);
    let tree = A11yTree::of(&mut scx);
    let sample = Facts::sample();

    let summary = tree
        .by_element_id("diagnostics-summary")
        .unwrap_or_else(|| panic!("no summary:\n{}", tree.dump()));
    assert_eq!(summary.role(), "List");
    let facts = tree.children(&summary);
    assert_eq!(facts.len(), 4, "{}", tree.dump());
    assert!(facts.iter().all(|f| f.role() == "ListItem"));
    let mirador_fact = tree.expect("ListItem", "Mirador");
    assert_eq!(mirador_fact.description(), Some(sample.version.as_str()));
    assert_eq!(mirador_fact.position_in_set(), Some(1));
    assert_eq!(mirador_fact.size_of_set(), Some(4));
    tree.expect("ListItem", &t!("settings-diagnostics-made"));
    // The mailbox's state in words, not its dot's colour alone.
    let mailbox = tree.expect("ListItem", &t!("settings-diagnostics-mailbox"));
    assert_eq!(
        mailbox.description(),
        Some(t!("settings-diagnostics-state-loaded").as_ref())
    );

    let accounts = tree.expect("List", &t!("settings-tab-accounts"));
    let items = tree.children(&accounts);
    assert_eq!(items.len(), sample.accounts.len(), "{}", tree.dump());
    let gmail = &items[0];
    assert_eq!(gmail.role(), "ListItem");
    assert_eq!(gmail.label(), Some("Gmail"));
    assert_eq!(gmail.position_in_set(), Some(1));
    assert_eq!(gmail.size_of_set(), Some(sample.accounts.len() as u64));
    let said = gmail.description().unwrap_or_default();
    for part in [
        t!("settings-diagnostics-shown"),
        t!("settings-diagnostics-all-kept"),
    ] {
        assert!(said.contains(part.as_ref()), "{said:?} lacks {part:?}");
    }
    assert!(!said.contains('·'), "{said:?}");
    // Gmail over IMAP is said without its dot.
    assert_eq!(
        items.last().and_then(|a| a.label()),
        Some(crate::a11y::spoken_join(["Gmail", "IMAP"]).as_str())
    );
    // The JMAP account's warning is said after its state.
    let jmap = tree.expect("ListItem", "JMAP");
    let said = jmap.description().unwrap_or_default();
    assert!(
        said.contains(t!("settings-diagnostics-waiting").as_ref()),
        "{said:?}"
    );

    let log = tree.expect("Log", &t!("settings-diagnostics-log-title"));
    let lines = tree.children(&log);
    assert_eq!(lines.len(), 6, "{}", tree.dump());
    assert!(lines.iter().all(|l| l.role() == "Label"));
    assert_eq!(
        lines[0].label(),
        Some(crate::a11y::spoken_join(["09:40:58", "mirador: started, version 1.6.2"]).as_str())
    );
}

/// The log's and the accounts' titles fold by a screen reader's Collapse and Expand, as a
/// click does, and say whether they are open.
#[test]
fn diagnostics_folds_by_expand_and_collapse() {
    use gpui::AccessibleAction::{Collapse, Expand};
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_diagnostics(&mirador, cx);
    let fold = |scx: &mut VisualTestContext, id: &str| {
        let tree = A11yTree::of(scx);
        tree.by_element_id(id)
            .unwrap_or_else(|| panic!("no {id}:\n{}", tree.dump()))
    };
    for (id, open) in [
        (
            "diagnostics-log-fold",
            (|s: &SettingsWindow| s.diagnostics_log) as fn(&SettingsWindow) -> bool,
        ),
        ("diagnostics-accounts-fold", |s: &SettingsWindow| {
            s.diagnostics_accounts
        }),
    ] {
        let node = fold(&mut scx, id);
        assert_eq!(node.role(), "Button");
        assert_eq!(node.expanded(), Some(true));
        assert!(node.actions().contains(&"Collapse"), "{:?}", node.actions());
        a11y_action(&mut scx, &node, Collapse);
        redraw(&mut scx);
        assert!(!settings.read_with(&scx, |s, _| open(s)).unwrap());
        let node = fold(&mut scx, id);
        assert_eq!(node.expanded(), Some(false));
        assert!(node.actions().contains(&"Expand"), "{:?}", node.actions());
        a11y_action(&mut scx, &node, Expand);
        redraw(&mut scx);
        assert!(settings.read_with(&scx, |s, _| open(s)).unwrap());
    }
    // Folded, the log's lines leave the tree with it.
    let node = fold(&mut scx, "diagnostics-log-fold");
    a11y_action(&mut scx, &node, Collapse);
    redraw(&mut scx);
    assert!(
        A11yTree::of(&mut scx)
            .find("Log", &t!("settings-diagnostics-log-title"))
            .is_none()
    );
}

/// Clear log asks first: an alert dialog with its question, Cancel and Clear as buttons;
/// Cancel leaves it.
#[test]
fn diagnostics_clear_log_asks_in_an_alert_dialog() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_diagnostics(&mirador, cx);
    let tree = A11yTree::of(&mut scx);
    press(
        &mut scx,
        &tree.expect("Button", &t!("settings-diagnostics-clear")),
    );
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    let dialog = tree.expect("AlertDialog", &t!("settings-diagnostics-clear-title"));
    assert_eq!(
        dialog.description(),
        Some(t!("settings-diagnostics-clear-detail").as_ref())
    );
    let buttons: Vec<_> = tree
        .descendants(&dialog)
        .into_iter()
        .filter(|n| n.role() == "Button")
        .filter_map(|n| n.label().map(str::to_string))
        .collect();
    assert_eq!(
        buttons,
        [
            t!("settings-cancel").to_string(),
            t!("settings-diagnostics-clear-confirm").to_string()
        ]
    );
    press(&mut scx, &tree.expect("Button", &t!("settings-cancel")));
    redraw(&mut scx);
    assert!(
        !settings
            .read_with(&scx, |s, _| s.confirm_clear_log)
            .unwrap()
    );
    assert!(
        A11yTree::of(&mut scx)
            .find("AlertDialog", &t!("settings-diagnostics-clear-title"))
            .is_none()
    );
}

#[test]
fn a_quick_action_is_read_and_changed_with_a_screen_reader() {
    use crate::quick_actions::{QuickAction, Then, set_current};
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    set_current(vec![QuickAction {
        id: "quick-1".into(),
        name: "File it".into(),
        key: Some("q".into()),
        read: Some(true),
        add_tags: vec!["Gone".into()],
        then: Then::Move("Away".into()),
        ..Default::default()
    }]);
    let (settings, mut scx) = open_settings(&mirador, cx);
    show(settings, &mut scx, Tab::Shortcuts);
    let tree = A11yTree::of(&mut scx);
    tree.expect("Button", &t!("quick-new"));
    let delete = tree.expect("Button", &t!("quick-delete"));
    press(&mut scx, &delete);
    redraw(&mut scx);
    A11yTree::of(&mut scx).expect(
        "AlertDialog",
        &t!("quick-delete-question", name = "File it"),
    );
    scx.simulate_keystrokes("escape");
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    let edit = tree.expect("Button", &t!("quick-edit"));
    press(&mut scx, &edit);
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    tree.expect("Heading", &t!("quick-title-edit"));
    tree.expect("TextInput", &t!("quick-name"));
    tree.expect("RadioGroup", &t!("quick-step-read"));
    tree.expect("RadioGroup", &t!("quick-step-star"));
    tree.expect("ComboBox", &t!("quick-step-add-tags"));
    tree.expect("ComboBox", &t!("quick-step-remind"));
    tree.expect("ComboBox", &t!("quick-folder"));
    tree.expect("Button", &t!("quick-tag-off", tag = "Gone"));
    let unread = tree.expect("RadioButton", &t!("quick-mark-unread"));
    assert_eq!(unread.selected(), Some(false));
    press(&mut scx, &unread);
    let read = settings
        .read_with(&scx, |s, _| s.quick.as_ref().map(|d| d.action.read))
        .unwrap();
    assert_eq!(read, Some(Some(false)));
}

/// Settings › Appearance › Sidebar: Accounts in the sidebar is a choice only while the slim
/// sidebar has them, and the choice is kept while that is off.
#[test]
fn the_accounts_leave_the_sidebar_only_while_the_slim_one_is_on() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_settings(&mirador, cx);
    show(settings, &mut scx, Tab::Appearance);
    let (slim, accounts) = (t!("settings-sidebar-slim"), t!("settings-sidebar-accounts"));
    // Each switch: on or off, and whether it can be changed.
    let now = |scx: &mut VisualTestContext| {
        redraw(scx);
        let tree = A11yTree::of(scx);
        [&slim, &accounts].map(|name| {
            let switch = tree.expect("Switch", name);
            (switch.toggled() == Some("True"), !switch.disabled())
        })
    };
    let flip = |scx: &mut VisualTestContext, name: &str| {
        let switch = A11yTree::of(scx).expect("Switch", name);
        press(scx, &switch);
    };
    assert_eq!(now(&mut scx), [(true, true), (true, true)]);
    flip(&mut scx, &accounts);
    assert_eq!(now(&mut scx), [(true, true), (false, true)]);
    assert!(!mirador.read_with(cx, |n, _| n.sidebar_prefs.lists_accounts()));
    // Without the slim sidebar the accounts are in the sidebar, and that can't be changed.
    flip(&mut scx, &slim);
    assert_eq!(now(&mut scx), [(false, true), (true, false)]);
    mirador.read_with(cx, |n, _| {
        assert!(n.sidebar_prefs.lists_accounts() && !n.sidebar_prefs.accounts)
    });
    flip(&mut scx, &slim);
    assert_eq!(now(&mut scx), [(true, true), (false, true)]);
}

/// Privacy & Security › Encrypted DNS: the server is a list with the one asked as its value,
/// and what came of asking it is said as it shows.
#[test]
fn the_dns_server_is_a_list_and_whether_it_answers_is_said() {
    use super::settings_dns::tests::ANSWER;
    use mirador_core::private_net::{NoAnswer, Provider};
    let mut app = gpui::TestAppContext::single();
    let (_one, _, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_settings(&mirador, cx);
    show(settings, &mut scx, Tab::Privacy);
    let pick = |provider: Option<Provider>, scx: &mut VisualTestContext| {
        settings
            .update(scx, |settings, _, cx| settings.pick_dns(provider, cx))
            .unwrap();
        redraw(scx);
        A11yTree::of(scx)
    };
    let tree = A11yTree::of(&mut scx);
    let list = tree.expect("ComboBox", &t!("settings-dns-server"));
    assert_eq!(list.value(), Some("Cloudflare (1.1.1.1)"));
    assert_eq!(
        list.description(),
        Some(t!("settings-dns-server-detail").as_ref())
    );
    assert!(
        tree.find("TextInput", &t!("settings-dns-address"))
            .is_none()
    );

    let tree = pick(Some(Provider::Quad9), &mut scx);
    let list = tree.expect("ComboBox", &t!("settings-dns-server"));
    assert_eq!(list.value(), Some("Quad9 (9.9.9.9)"));
    let says = tree.expect("Status", &t!("settings-dns-answers", server = "Quad9"));
    assert_eq!(says.live(), Some("Polite"));
    for (failure, says) in [
        (
            NoAnswer::Unreachable,
            t!("settings-dns-unreachable", server = "Google"),
        ),
        (
            NoAnswer::Certificate,
            t!("settings-dns-certificate", server = "Google"),
        ),
        (
            NoAnswer::NotDns,
            t!("settings-dns-no-answer-https", server = "Google"),
        ),
    ] {
        ANSWER.set(Err(failure));
        pick(Some(Provider::Google), &mut scx).expect("Status", &says);
    }

    // Custom: a named field, a named button, and an address refused is an alert.
    let tree = pick(None, &mut scx);
    let list = tree.expect("ComboBox", &t!("settings-dns-server"));
    assert_eq!(list.value(), Some(t!("settings-dns-custom").as_ref()));
    tree.expect("Status", &t!("settings-dns-not-saved", server = "Google"));
    tree.expect("TextInput", &t!("settings-dns-address"));
    let save = tree.expect("Button", &t!("settings-dns-save"));
    press(&mut scx, &save);
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    let alert = tree.expect("Alert", &t!("settings-dns-address-empty"));
    assert_eq!(alert.live(), Some("Assertive"));

    // Off: neither shows.
    let switch = tree.expect("Switch", &t!("settings-encrypted-dns"));
    press(&mut scx, &switch);
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    assert!(tree.find("ComboBox", &t!("settings-dns-server")).is_none());
    assert!(
        tree.find("TextInput", &t!("settings-dns-address"))
            .is_none()
    );
}

/// Appearance › Focused Inbox: the strength, a switch for each kind of mail and the senders
/// put in a tab are there once an inbox is split, each named, and each does what it says.
#[test]
fn what_goes_to_other_is_picked_pressed_and_undone() {
    use mirador_core::sorting::{Category, Kind, Strength};
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@work.example", "w1");
    fake.sort_here();
    let (_one, _, mirador, cx) = launched_with(&mut app, std::slice::from_ref(&fake));
    let (settings, mut scx) = open_settings(&mirador, cx);
    show(settings, &mut scx, Tab::Appearance);
    let strength = t!("settings-focus-strength");
    let senders = t!("settings-focus-senders");
    let tree = A11yTree::of(&mut scx);
    assert!(tree.find("RadioGroup", &strength).is_none(), "one list");
    assert!(tree.find("Heading", &senders).is_none());
    press(
        &mut scx,
        &tree.expect("Switch", &t!("settings-focused-inbox")),
    );
    redraw(&mut scx);

    let tree = A11yTree::of(&mut scx);
    let picked = |tree: &A11yTree| {
        let options = tree.children(&tree.expect("RadioGroup", &strength));
        let on: Vec<_> = options
            .iter()
            .filter(|o| o.toggled() == Some("True"))
            .map(|o| o.label().unwrap_or_default().to_string())
            .collect();
        assert_eq!(on.len(), 1);
        on[0].clone()
    };
    assert_eq!(picked(&tree), t!("settings-focus-balanced").as_ref());
    let kinds = |tree: &A11yTree| {
        [
            t!("settings-other-newsletters"),
            t!("settings-other-promotions"),
            t!("settings-other-lists"),
            t!("settings-other-receipts"),
        ]
        .map(|name| tree.expect("Switch", &name).toggled() == Some("True"))
    };
    assert_eq!(kinds(&tree), [true, true, true, false]);

    // Strict: receipts go along, until one is set otherwise.
    press(
        &mut scx,
        &tree.expect("RadioButton", &t!("settings-focus-strict")),
    );
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    assert_eq!(picked(&tree), t!("settings-focus-strict").as_ref());
    assert_eq!(kinds(&tree), [true; 4]);
    press(
        &mut scx,
        &tree.expect("Switch", &t!("settings-other-lists")),
    );
    redraw(&mut scx);
    assert_eq!(kinds(&A11yTree::of(&mut scx)), [true, true, false, true]);
    crate::settings::flush();
    let saved = crate::settings::load().inbox_sorting;
    assert_eq!(saved.strength(), Strength::Strict);
    assert!(!saved.takes(Kind::Lists));

    // The senders: how to add one, then each with the other tab and Remove.
    let none = t!("settings-focus-senders-none");
    assert!(A11yTree::of(&mut scx).find("Label", &none).is_some());
    let contacts = fake.contacts().expect("sorts here").clone();
    use mirador_core::mail::Provider as _;
    fake.choose_category("ana@friends.example", Some(Category::Updates));
    fake.choose_category("ben@shop.example", Some(Category::Forums));
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    assert!(tree.find("Label", &none).is_none());
    let to_other = tree.expect("Button", &t!("settings-focus-senders-to-other"));
    assert_eq!(to_other.description(), Some("ana@friends.example"));
    press(&mut scx, &to_other);
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    assert!(
        tree.find("Button", &t!("settings-focus-senders-to-other"))
            .is_none(),
        "both are in Other"
    );
    assert!(
        contacts
            .chosen_senders()
            .iter()
            .all(|s| s.category.is_other())
    );
    for left in [1, 0] {
        let tree = A11yTree::of(&mut scx);
        press(
            &mut scx,
            &tree.expect("Button", &t!("settings-focus-senders-remove")),
        );
        redraw(&mut scx);
        assert_eq!(contacts.chosen_senders().len(), left);
    }
    assert!(A11yTree::of(&mut scx).find("Label", &none).is_some());

    // One list again: nothing to set.
    let tree = A11yTree::of(&mut scx);
    press(
        &mut scx,
        &tree.expect("Switch", &t!("settings-focused-inbox")),
    );
    redraw(&mut scx);
    let tree = A11yTree::of(&mut scx);
    assert!(tree.find("RadioGroup", &strength).is_none());
    assert!(tree.find("Heading", &senders).is_none());
}

/// Focused and Other are set in one place: the switch for every account, and each one's own
/// under it. An account's page only says so, and leads there.
#[test]
fn focused_and_other_are_turned_on_in_one_place() {
    let mut app = gpui::TestAppContext::single();
    let fakes = [
        server_with("me@work.example", "w1"),
        server_with("me@home.example", "h1"),
    ];
    let (_one, ids, mirador, cx) = launched_with(&mut app, &fakes);
    let (settings, mut scx) = open_settings(&mirador, cx);
    show(settings, &mut scx, Tab::Appearance);
    let every = t!("settings-focused-inbox");
    let on = |tree: &A11yTree, name: &str| tree.expect("Switch", name).toggled() == Some("True");
    let flip = |scx: &mut VisualTestContext, name: &str| {
        let switch = A11yTree::of(scx).expect("Switch", name);
        press(scx, &switch);
        redraw(scx);
        A11yTree::of(scx)
    };
    let styles = |cx: &VisualTestContext| {
        mirador.read_with(cx, |n, _| {
            let halved = |a| n.settings.categories(a) == CategoryStyle::ImportantOther;
            let accounts = n.settings.accounts.iter();
            accounts.map(halved).collect::<Vec<_>>()
        })
    };
    let tree = A11yTree::of(&mut scx);
    assert!(!on(&tree, &every));
    assert!(tree.find("Switch", "me@work.example").is_none());

    let tree = flip(&mut scx, &every);
    assert!(on(&tree, &every) && on(&tree, "me@work.example") && on(&tree, "me@home.example"));
    assert_eq!(styles(&scx), [true, true]);
    // One set apart: the rest stay, and the switch for every account too.
    let tree = flip(&mut scx, "me@work.example");
    assert!(on(&tree, &every) && !on(&tree, "me@work.example") && on(&tree, "me@home.example"));
    assert_eq!(styles(&scx), [false, true]);

    // The account's page has no switch of its own for it.
    let account = |scx: &mut VisualTestContext, id: &String| {
        settings
            .update(scx, |s, _, cx| {
                s.show(Tab::Accounts, None, cx);
                s.open_account_page(Some(id.clone()));
                cx.notify();
            })
            .unwrap();
        redraw(scx);
        A11yTree::of(scx)
    };
    let categories = t!("settings-inbox-categories");
    let change = t!("settings-inbox-categories-change");
    let tree = account(&mut scx, &ids[0]);
    let choice = tree.expect("RadioGroup", &categories);
    assert_eq!(tree.children(&choice).len(), 2, "off, or categories");
    assert!(tree.find("Button", &change).is_none());
    let tree = account(&mut scx, &ids[1]);
    assert!(tree.find("RadioGroup", &categories).is_none());
    press(&mut scx, &tree.expect("Button", &change));
    redraw(&mut scx);
    assert!(
        settings
            .read_with(&scx, |s, _| s.tab == Tab::Appearance)
            .unwrap()
    );

    // The last one off: off for all, and nothing more to set.
    let tree = flip(&mut scx, "me@home.example");
    assert!(!on(&tree, &every));
    assert!(tree.find("Switch", "me@home.example").is_none());
    assert_eq!(styles(&scx), [false, false]);
    assert!(!mirador.read_with(cx, |n, _| n.settings.focused_inbox));
}
