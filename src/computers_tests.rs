//! Setting this computer up from another one (`computers`, `add_account/computer.rs`) or from a
//! phone (`add_account/phone.rs`), in GPUI's test app. The other device is the engine's own side
//! of it (`Offer`, `Delivery`, `Handover`), over this machine's network, with a clock of its own.

use std::sync::Mutex;

use super::app_tests::{account, frames, imap_servers, launched_with, server_with, serves};
use super::*;
use gpui::VisualTestContext;
use mirador_core::phone_setup::{
    CalendarLook, CalendarSignIn, Delivery, Handover, Hello, Offer, OfferState, Pairing, Parcel,
    Reply, Secret, SignIn, SignIns,
};
use mirador_core::settings::Settings;

/// Keeps the app going until `what` is there.
fn until<T>(
    mirador: &Entity<Mirador>,
    cx: &mut VisualTestContext,
    what: impl Fn(&Mirador) -> Option<T>,
) -> T {
    let end = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        cx.executor().advance_clock(Duration::from_millis(200));
        cx.run_until_parked();
        if let Some(found) = mirador.read_with(cx, |n, _| what(n)) {
            return found;
        }
        assert!(std::time::Instant::now() < end, "it did not come");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The other computer: its accounts at these addresses, its interface at 125%.
fn other(emails: &[&str]) -> Settings {
    let mut settings = Settings::default();
    for (n, email) in emails.iter().enumerate() {
        let id = format!("{n:012x}");
        let account = account(&id, email, Some(imap_servers(email)));
        settings.accounts.push(account);
    }
    settings.interface_zoom = 125;
    settings
}

fn bytes(settings: &Settings) -> Vec<u8> {
    let app = [("list", serde_json::json!({}))];
    let app = app.into_iter().map(|(name, part)| (name.to_string(), part));
    mirador_core::backup::export_with(settings, app.collect(), |_| Vec::new()).unwrap()
}

/// Signed in to the accounts at `emails`.
fn signed_in(emails: &[&str]) -> SignIns {
    let accounts = emails.iter().map(|email| {
        let servers = imap_servers(email);
        SignIn {
            email: email.to_string(),
            secret: Secret::Password {
                imap: servers.imap.host,
                smtp: servers.smtp.host,
                password: format!("{email}'s secret"),
                smtp_password: None,
            },
        }
    });
    SignIns {
        accounts: accounts.collect(),
        ..SignIns::default()
    }
}

/// Calendars that ask no network and no keychain but the tests' own.
fn calendars_in_memory(mirador: &Entity<Mirador>, cx: &mut VisualTestContext) {
    mirador.update(cx, |n, cx| {
        n.calendar.desk.update(cx, |desk, cx| {
            let server = mirador_calendar::fake::Fake::new(Default::default());
            desk.ask(Arc::new(server), Default::default(), cx);
        })
    });
}

/// The app as it is on a computer it was just installed on: the welcome, with its cards.
fn new_computer(
    app: &mut gpui::TestAppContext,
) -> (
    super::app_tests::OneApp,
    Entity<Mirador>,
    &mut VisualTestContext,
) {
    let (one, _, mirador, cx) = launched_with(app, &[server_with("before@example.com", "b1")]);
    calendars_in_memory(&mirador, cx);
    mirador.update(cx, |n, cx| {
        n.settings.accounts.clear();
        n.settings.active = String::new();
        n.reset_account(String::new(), cx);
        n.connect(false, cx);
    });
    frames(cx, 3);
    assert!(mirador.read_with(cx, |n, _| n.status == Status::SignedOut));
    (one, mirador, cx)
}

/// Its card pressed, as someone would.
fn press_card(cx: &mut VisualTestContext) {
    let card = cx.debug_bounds("account-choice-3").expect("the card");
    cx.simulate_click(card.center(), Default::default());
    frames(cx, 2);
}

/// `code` typed and sent with Return, and the number both show once the other one was found.
fn connects(
    mirador: &Entity<Mirador>,
    offer: &Offer,
    code: &str,
    cx: &mut VisualTestContext,
) -> String {
    cx.simulate_input(code);
    cx.simulate_keystrokes("enter");
    let number = until(mirador, cx, |n| n.computer_number());
    // It says so there a moment later.
    let theirs = until(mirador, cx, |_| match offer.state() {
        OfferState::Asking { number, .. } => Some(number),
        _ => None,
    });
    assert_eq!(number, theirs);
    number
}

fn emails(n: &Mirador) -> Vec<String> {
    n.settings
        .accounts
        .iter()
        .map(|a| a.email.clone())
        .collect()
}

#[test]
fn a_new_computer_gets_everything_with_the_code_typed_from_another() {
    let mut app = gpui::TestAppContext::single();
    let (_one, mirador, cx) = new_computer(&mut app);
    let work = server_with("me@work.example", "w1");
    serves(&work);
    let offer = Offer::open_asking().unwrap();
    press_card(cx);
    assert!(
        cx.debug_bounds("account-sheet").is_some(),
        "over the welcome"
    );
    // Typed as people do: small letters, and dashes for the spaces.
    let code = offer.typed().unwrap().to_lowercase().replace(' ', "-");
    let number = connects(&mirador, &offer, &code, cx);
    frames(cx, 2);
    assert!(cx.debug_bounds("computer-number").is_some());
    let hello = offer.hello().unwrap();
    assert!(hello.computer && hello.has.is_empty());
    assert!(
        mirador.read_with(cx, |n, _| emails(n).is_empty()),
        "not yet"
    );

    // Yes, there. One of its accounts has no sign-in to give.
    let settings = other(&["me@work.example", "me@home.example"]);
    let pairing = Pairing::new(28_700).unwrap();
    let link = "https://calendar.example/secret.ics".to_string();
    let sign_ins = SignIns {
        calendars: vec![CalendarSignIn::Link {
            name: "Family".into(),
            url: link.clone(),
        }],
        looks: vec![CalendarLook {
            url: link,
            name: None,
            color: Some(0x00aa55),
            hidden: false,
        }],
        pairing: Some(pairing.clone()),
        ..signed_in(&["me@work.example"])
    };
    offer.give(&number, bytes(&settings), &sign_ins).unwrap();
    let taken = until(&mirador, cx, |n| n.computer_taken());
    assert_eq!(taken.signed_in, ["me@work.example"]);
    assert_eq!(taken.signed_out, ["me@home.example"]);
    assert!(taken.missing.is_empty());

    // Its accounts, its settings and its calendars are here, and its mail opens.
    until(&mirador, cx, |n| (n.status == Status::Ready).then_some(()));
    mirador.read_with(cx, |n, cx| {
        assert_eq!(emails(n), ["me@work.example", "me@home.example"]);
        assert_eq!(n.settings.interface_zoom, 125);
        assert_eq!(n.account_id, n.settings.accounts[0].id);
        let kept = mirador_core::servers::stored_password(&n.account_id).unwrap();
        assert_eq!(kept.as_deref(), Some("me@work.example's secret"));
        assert!(n.mails.iter().any(|mail| mail.id.as_deref() == Some("w1")));
        let desk = n.calendar.desk.read(cx);
        let calendars = desk.book().calendars();
        assert_eq!(calendars.len(), 1);
        assert_eq!(
            (calendars[0].name.as_str(), calendars[0].color),
            ("Family", 0x00aa55)
        );
        // It stays paired.
        assert_eq!(n.settings.paired_computers.len(), 1);
        assert_eq!(n.settings.paired_computers[0].id, pairing.id);
    });
    // What is left to do stays up until it was read.
    frames(cx, 2);
    assert!(cx.debug_bounds("computer-done").is_some());
    cx.simulate_keystrokes("enter");
    frames(cx, 2);
    assert!(mirador.read_with(cx, |n, _| n.account_sheet.is_none()));
}

#[test]
fn a_computer_in_use_gets_the_accounts_it_does_not_have_and_keeps_its_settings() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    calendars_in_memory(&mirador, cx);
    let home = server_with("me@home.example", "h1");
    serves(&home);
    mirador_core::servers::store_password(&ids[0], "its own").unwrap();
    let zoom = mirador.read_with(cx, |n, _| n.settings.interface_zoom);
    let offer = Offer::open_asking().unwrap();
    mirador.update(cx, |n, cx| n.open_account_sheet(None, cx));
    frames(cx, 2);
    press_card(cx);
    // Pasted this time, as it was copied.
    let code = offer.typed().unwrap().to_string();
    let number = connects(&mirador, &offer, &code, cx);
    // The other one offers what is not here.
    let has = offer.hello().unwrap().has;
    assert!(has.contains(&phone_setup_mark("me@work.example")));
    let both = ["me@work.example", "me@home.example"];
    offer
        .give(&number, bytes(&other(&both)), &signed_in(&both))
        .unwrap();
    // Nothing is left to do: the sheet goes by itself, and a notice says what came.
    until(&mirador, cx, |n| n.account_sheet.is_none().then_some(()));
    mirador.read_with(cx, |n, _| {
        assert_eq!(emails(n), both);
        assert_eq!(n.settings.interface_zoom, zoom);
        assert_eq!(n.account_id, ids[0], "the account shown stays");
        let notice = n.notice.as_ref().expect("a notice");
        assert!(notice.contains("me@home.example") && !notice.contains("me@work.example"));
        // Its own sign-in stays its own.
        let kept = mirador_core::servers::stored_password(&ids[0]).unwrap();
        assert_eq!(kept.as_deref(), Some("its own"));
        assert_eq!(n.settings.accounts[0].id, ids[0]);
    });
    let added = mirador.read_with(cx, |n, _| n.settings.accounts[1].id.clone());
    until(&mirador, cx, |n| {
        n.others.contains_key(&added).then_some(())
    });
}

fn phone_setup_mark(email: &str) -> String {
    mirador_core::phone_setup::mail_mark(email)
}

#[test]
fn a_wrong_code_a_no_and_leaving_bring_nothing_and_the_next_code_works() {
    let mut app = gpui::TestAppContext::single();
    let (_one, mirador, cx) = new_computer(&mut app);
    let error = |cx: &mut VisualTestContext| mirador.read_with(cx, |n, _| n.computer_error());
    let clear = |cx: &mut VisualTestContext| cx.simulate_keystrokes("secondary-a backspace");
    press_card(cx);

    // Too short, then with one letter wrong: said before anything is asked of the network.
    let offer = Offer::open_asking().unwrap();
    let code = offer.typed().unwrap().to_string();
    cx.simulate_input(&code[..9]);
    assert_eq!(error(cx), None, "not while it is typed");
    cx.simulate_keystrokes("enter");
    assert_eq!(error(cx), Some(t!("computer-whole-code")));
    clear(cx);
    let last = if code.ends_with('7') { "8" } else { "7" };
    cx.simulate_input(&format!("{}{last}", &code[..code.len() - 1]));
    assert_eq!(error(cx), Some(t!("computer-check-code")));
    clear(cx);
    assert_eq!(error(cx), None);

    // No, there: the page is as before, and says so.
    connects(&mirador, &offer, &code, cx);
    drop(offer);
    until(&mirador, cx, |n| n.computer_error().map(|_| ()));
    assert_eq!(error(cx), Some(t!("computer-not-sent")));

    // Back while the other one asks: it is told, and a yes there comes too late.
    let offer = Offer::open_asking().unwrap();
    frames(cx, 2);
    clear(cx);
    let code = offer.typed().unwrap().to_string();
    let number = connects(&mirador, &offer, &code, cx);
    mirador.update(cx, |n, cx| n.close_account_sheet(cx));
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while matches!(offer.state(), OfferState::Asking { .. }) {
        assert!(std::time::Instant::now() < end, "it was not told");
        std::thread::sleep(Duration::from_millis(20));
    }
    let gift = bytes(&other(&["me@work.example"]));
    assert!(
        offer
            .give(&number, gift.clone(), &SignIns::default())
            .is_err()
    );
    frames(cx, 3);
    assert!(mirador.read_with(cx, |n, _| emails(n).is_empty()));

    // The same code again, while it still works.
    press_card(cx);
    let number = connects(&mirador, &offer, &code, cx);
    offer.give(&number, gift, &SignIns::default()).unwrap();
    let taken = until(&mirador, cx, |n| n.computer_taken());
    assert_eq!(taken.signed_out, ["me@work.example"]);
    assert_eq!(mirador.read_with(cx, |n, _| emails(n)), ["me@work.example"]);
}

/// The page with a code for a phone, by its link, and the code once it is there.
fn code_for_phone(mirador: &Entity<Mirador>, cx: &mut VisualTestContext) -> String {
    let link = cx.debug_bounds("computer-other-way").expect("the link");
    cx.simulate_click(link.center(), Default::default());
    let code = until(mirador, cx, |n| n.code_for_phone());
    frames(cx, 2);
    assert!(cx.debug_bounds("phone-code").is_some());
    code
}

/// A phone that scans `code`, and the number here is the one it shows.
fn scans(mirador: &Entity<Mirador>, code: &str, cx: &mut VisualTestContext) -> Handover {
    let phone = Handover::connect(code, "Mira's iPhone", &Default::default()).unwrap();
    let number = until(mirador, cx, |n| n.computer_number());
    assert_eq!(number, phone.number());
    frames(cx, 2);
    assert!(cx.debug_bounds("computer-number").is_some());
    phone
}

#[test]
fn a_new_computer_gets_everything_from_a_phone_that_scans_its_code() {
    let mut app = gpui::TestAppContext::single();
    let (_one, mirador, cx) = new_computer(&mut app);
    let work = server_with("me@work.example", "w1");
    serves(&work);
    press_card(cx);
    let code = code_for_phone(&mirador, cx);
    assert!(mirador_core::phone_setup::is_request(&code));

    // No, on the phone: it says so here, and the code still works.
    let phone = scans(&mirador, &code, cx);
    assert!(phone.computer().computer && phone.computer().has.is_empty());
    drop(phone);
    until(&mirador, cx, |n| n.computer_error().map(|_| ()));
    let says = t!("computer-phone-left", device = "Mira's iPhone");
    assert_eq!(mirador.read_with(cx, |n, _| n.computer_error()), Some(says));
    assert_eq!(
        mirador.read_with(cx, |n, _| n.code_for_phone()),
        Some(code.clone())
    );

    // Yes: one of its accounts has no sign-in to give.
    let phone = scans(&mirador, &code, cx);
    assert_eq!(mirador.read_with(cx, |n, _| n.computer_error()), None);
    let settings = other(&["me@work.example", "me@home.example"]);
    let gave = phone.give(
        &bytes(&settings),
        &signed_in(&["me@work.example"]),
        &Default::default(),
    );
    assert_eq!(gave, Ok(true));
    let taken = until(&mirador, cx, |n| n.computer_taken());
    assert_eq!(taken.signed_in, ["me@work.example"]);
    assert_eq!(taken.signed_out, ["me@home.example"]);
    until(&mirador, cx, |n| (n.status == Status::Ready).then_some(()));
    mirador.read_with(cx, |n, _| {
        assert_eq!(emails(n), ["me@work.example", "me@home.example"]);
        assert_eq!(n.settings.interface_zoom, 125);
        let kept = mirador_core::servers::stored_password(&n.account_id).unwrap();
        assert_eq!(kept.as_deref(), Some("me@work.example's secret"));
        assert!(n.mails.iter().any(|mail| mail.id.as_deref() == Some("w1")));
        // Not paired: the phone is no computer that is asked for more.
        assert!(n.settings.paired_computers.is_empty() && n.settings.paired_phones.is_empty());
    });
    frames(cx, 2);
    cx.simulate_keystrokes("enter");
    frames(cx, 2);
    assert!(mirador.read_with(cx, |n, _| n.account_sheet.is_none()));
}

#[test]
fn a_computer_in_use_tells_a_phone_what_it_has_and_only_adds_the_rest() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    calendars_in_memory(&mirador, cx);
    let home = server_with("me@home.example", "h1");
    serves(&home);
    let zoom = mirador.read_with(cx, |n, _| n.settings.interface_zoom);
    mirador.update(cx, |n, cx| n.open_account_sheet(None, cx));
    frames(cx, 2);
    press_card(cx);
    let code = code_for_phone(&mirador, cx);
    let phone = scans(&mirador, &code, cx);
    let has = &phone.computer().has;
    assert!(has.contains(&phone_setup_mark("me@work.example")));
    let both = ["me@work.example", "me@home.example"];
    let gave = phone.give(
        &bytes(&other(&both)),
        &signed_in(&both),
        &Default::default(),
    );
    assert_eq!(gave, Ok(true));
    until(&mirador, cx, |n| n.account_sheet.is_none().then_some(()));
    mirador.read_with(cx, |n, _| {
        assert_eq!(emails(n), both);
        assert_eq!(n.settings.interface_zoom, zoom);
        assert_eq!(n.account_id, ids[0], "the account shown stays");
        let notice = n.notice.as_ref().expect("a notice");
        assert!(notice.contains("me@home.example") && !notice.contains("me@work.example"));
    });
}

#[test]
fn leaving_the_code_for_a_phone_ends_it_and_the_typed_way_is_one_press_away() {
    let mut app = gpui::TestAppContext::single();
    let (_one, mirador, cx) = new_computer(&mut app);
    press_card(cx);
    let code = code_for_phone(&mirador, cx);
    let phone = scans(&mirador, &code, cx);
    mirador.update(cx, |n, cx| n.close_account_sheet(cx));
    frames(cx, 3);
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while phone.is_open() {
        assert!(std::time::Instant::now() < end, "it was not told");
        cx.executor().advance_clock(Duration::from_millis(200));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
    }
    let gift = bytes(&other(&["me@work.example"]));
    let gave = phone.give(&gift, &SignIns::default(), &Default::default());
    assert!(gave.is_err());
    frames(cx, 3);
    assert!(mirador.read_with(cx, |n, _| emails(n).is_empty()));

    // To the code for a phone and back by the keyboard alone; the field takes a code at once.
    press_card(cx);
    cx.simulate_keystrokes("tab enter");
    until(&mirador, cx, |n| n.code_for_phone());
    frames(cx, 2);
    cx.simulate_keystrokes("enter");
    frames(cx, 2);
    assert!(mirador.read_with(cx, |n, _| n.code_for_phone()).is_none());
    let offer = Offer::open_asking().unwrap();
    let typed = offer.typed().unwrap().to_string();
    connects(&mirador, &offer, &typed, cx);
}

/// The other computer, once an account was added there for this one.
struct Door {
    parcel: Parcel,
    kept: Arc<Mutex<Vec<Hello>>>,
}

impl Reply for Door {
    fn parcel(&self, _: &str, hello: &Hello) -> Option<Parcel> {
        assert!(hello.computer);
        Some(self.parcel.clone())
    }

    fn kept(&self, _: &str, hello: &Hello) {
        self.kept.lock().unwrap().push(hello.clone());
    }
}

#[test]
fn an_account_added_there_later_comes_by_itself_until_the_pairing_ends() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, mirador, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    calendars_in_memory(&mirador, cx);
    let later = server_with("me@later.example", "l1");
    serves(&later);
    let port = mirador_core::phone_setup::free_port().unwrap();
    let pairing = Pairing::new(port).unwrap();
    mirador_core::phone_setup::keep_pairing(&pairing).unwrap();
    let kept = Arc::new(Mutex::new(Vec::new()));
    let door = Door {
        parcel: Parcel {
            settings: bytes(&other(&["me@later.example"])),
            sign_ins: signed_in(&["me@later.example"]),
        },
        kept: kept.clone(),
    };
    let delivery = Delivery::open(port, std::slice::from_ref(&pairing.id), door).unwrap();
    mirador.update(cx, |n, cx| {
        let mut computer = mirador_core::phone_setup::PairedComputer::of(&pairing);
        computer.name = "MacBook Pro".into();
        n.settings.paired_computers = vec![computer];
        n.ask_computers(cx);
    });
    until(&mirador, cx, |n| (emails(n).len() == 2).then_some(()));
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while kept.lock().unwrap().is_empty() {
        cx.run_until_parked();
        assert!(
            std::time::Instant::now() < end,
            "it was not told what was kept"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        kept.lock().unwrap()[0]
            .has
            .contains(&phone_setup_mark("me@later.example"))
    );
    mirador.read_with(cx, |n, _| {
        assert_eq!(n.account_id, ids[0], "the account shown stays");
        let notice = n.notice.as_ref().expect("a notice");
        assert!(notice.contains("MacBook Pro") && notice.contains("me@later.example"));
    });
    drop(delivery);

    // Forgotten: its key is gone, and what came stays.
    mirador.update(cx, |n, cx| n.forget_computer(&pairing.id, cx));
    until(&mirador, cx, |_| {
        let key = mirador_core::phone_setup::stored_pairing(&pairing.id).unwrap();
        key.is_none().then_some(())
    });
    mirador.read_with(cx, |n, _| {
        assert!(n.settings.paired_computers.is_empty());
        assert_eq!(emails(n).len(), 2);
    });
}
