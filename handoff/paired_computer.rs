//! Throwaway, never committed to the engine: a computer that a phone scans, stays paired with,
//! gets a later account from, and scans again. Its keychain is in memory: it never touches the
//! system's. Files in the folder given: code.txt, number.txt, later.txt (made by you once the phone
//! may get the later account), code2.txt, number2.txt.
use nimbra_core::phone_setup::{
    self, CalendarSignIn, Delivery, Hello, Offer, OfferState, Pairing, Parcel, Reply, Secret, SignIn,
    SignIns,
};
use nimbra_core::servers::{Security, Server, Servers};
use nimbra_core::settings::{AccountRef, Settings};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn account(id: &str, email: &str, imap: bool) -> AccountRef {
    let server = |host: &str, port| Server {
        host: host.into(),
        port,
        security: Security::Tls,
        certificate: None,
        username: None,
    };
    let servers = imap.then(|| Servers {
        username: email.into(),
        imap: server("imap.example.com", 993),
        smtp: server("smtp.example.com", 465),
    });
    let mut account: AccountRef =
        serde_json::from_value(serde_json::json!({ "id": id, "email": email })).unwrap();
    account.servers = servers;
    account
}

fn password(email: &str) -> SignIn {
    SignIn {
        email: email.into(),
        secret: Secret::Password {
            imap: "imap.example.com".into(),
            smtp: "smtp.example.com".into(),
            password: "open sesame".into(),
            smtp_password: None,
        },
    }
}

fn settings(accounts: Vec<AccountRef>) -> Vec<u8> {
    let settings = Settings {
        accounts,
        ..Settings::default()
    };
    nimbra_core::backup::export(&settings, Default::default()).unwrap()
}

#[derive(Default)]
struct Desk {
    parcel: Mutex<Option<Parcel>>,
    has: Mutex<Vec<usize>>,
}

struct Door(Arc<Desk>);

impl Reply for Door {
    fn parcel(&self, _: &str, hello: &Hello) -> Option<Parcel> {
        println!("{} came, with {} accounts and calendars", hello.name, hello.has.len());
        self.0.has.lock().unwrap().push(hello.has.len());
        self.0.parcel.lock().unwrap().take()
    }
    fn kept(&self, _: &str, hello: &Hello) {
        println!("{} has {} accounts and calendars now", hello.name, hello.has.len());
        self.0.has.lock().unwrap().push(hello.has.len());
    }
}

fn wait(why: &str, mut what: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(600);
    while !what() {
        if Instant::now() > end {
            println!("over: did not come: {why}");
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Shows a code and gives this to the phone that scans it, four seconds after its number is up.
fn give(folder: &Path, code: &str, number_file: &str, settings: Vec<u8>, sign_ins: &SignIns) {
    let offer = Offer::open_asking().expect("a network");
    std::fs::write(folder.join(code), offer.code()).unwrap();
    println!("{code} is there");
    let mut settings = Some(settings);
    wait("a phone that scans", || match offer.state() {
        OfferState::Asking { device, number } => {
            if let Some(settings) = settings.take() {
                let hello = offer.hello().unwrap_or_default();
                println!("{device} asks, number {number}, has {} already", hello.has.len());
                std::fs::write(folder.join(number_file), &number).unwrap();
                std::thread::sleep(Duration::from_secs(4));
                offer.give(&number, settings, sign_ins).unwrap();
            }
            false
        }
        OfferState::Sent { device } => {
            println!("sent to {device}");
            true
        }
        OfferState::Expired | OfferState::Unconfirmed { .. } => {
            println!("over: nobody took it");
            std::process::exit(1)
        }
        _ => false,
    });
}

fn main() {
    nimbra_core::testing::keychain_in_memory();
    let folder = PathBuf::from(std::env::args().nth(1).expect("a folder"));
    std::fs::create_dir_all(&folder).unwrap();
    for old in ["code.txt", "number.txt", "later.txt", "code2.txt", "number2.txt"] {
        let _ = std::fs::remove_file(folder.join(old));
    }
    let pairing = Pairing::new(phone_setup::free_port().unwrap()).unwrap();
    phone_setup::keep_pairing(&pairing).unwrap();
    let first = vec![
        account("c0a1", "ana@example.org", true),
        account("c0a2", "bo@example.org", true),
    ];
    let sign_ins = SignIns {
        accounts: vec![password("ana@example.org")],
        calendars: vec![CalendarSignIn::Link {
            name: "Holidays".into(),
            url: "https://example.com/holidays.ics".into(),
        }],
        pairing: Some(pairing.clone()),
        ..SignIns::default()
    };
    give(&folder, "code.txt", "number.txt", settings(first), &sign_ins);

    let desk = Arc::new(Desk::default());
    let open = || Delivery::open(pairing.port, std::slice::from_ref(&pairing.id), Door(desk.clone())).unwrap();
    let delivery = open();
    wait("the phone saying what it has", || !desk.has.lock().unwrap().is_empty());
    wait("later.txt", || folder.join("later.txt").exists());
    *desk.parcel.lock().unwrap() = Some(Parcel {
        settings: settings(vec![account("c0a3", "later@example.org", true)]),
        sign_ins: SignIns {
            accounts: vec![password("later@example.org")],
            ..SignIns::default()
        },
    });
    println!("later@example.org waits for the phone");
    let before = desk.has.lock().unwrap().last().copied().unwrap_or(0);
    wait("the phone taking it", || desk.has.lock().unwrap().last().is_some_and(|has| *has > before));
    drop(delivery);

    let again = SignIns {
        pairing: Some(pairing.clone()),
        ..SignIns::default()
    };
    give(&folder, "code2.txt", "number2.txt", settings(Vec::new()), &again);
    let seen = desk.has.lock().unwrap().len();
    let _delivery = open();
    wait("the phone after the second scan", || desk.has.lock().unwrap().len() > seen);
    println!("all done");
}
