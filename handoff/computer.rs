//! Throwaway, never committed to the engine: a computer that shows a code and says yes to the
//! first phone that scans it. Writes the code to code.txt and the number to number.txt in the
//! folder given, and ends once the phone has everything.
use nimbra_core::phone_setup::{CalendarSignIn, Offer, OfferState, Secret, SignIn, SignIns};
use nimbra_core::servers::{Security, Server, Servers};
use nimbra_core::settings::{AccountRef, Settings};
use std::{path::PathBuf, time::Duration};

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

fn main() {
    let folder = PathBuf::from(std::env::args().nth(1).expect("a folder"));
    std::fs::create_dir_all(&folder).unwrap();
    for old in ["code.txt", "number.txt"] {
        let _ = std::fs::remove_file(folder.join(old));
    }
    let settings = Settings {
        accounts: vec![
            account("c0a1", "ana@example.org", true),
            account("c0a2", "bo@example.org", true),
            account("c0a3", "ben@gmail.com", false),
        ],
        ..Settings::default()
    };
    let sign_ins = SignIns {
        accounts: vec![SignIn {
            email: "ana@example.org".into(),
            secret: Secret::Password {
                imap: "imap.example.com".into(),
                smtp: "smtp.example.com".into(),
                password: "open sesame".into(),
                smtp_password: None,
            },
        }],
        calendars: vec![
            CalendarSignIn::Link {
                name: "Holidays".into(),
                url: "https://example.com/holidays.ics".into(),
            },
            CalendarSignIn::Google {
                user: "ben@gmail.com".into(),
                home: "https://apidata.googleusercontent.com/caldav/v2/ben/user".into(),
            },
        ],
        ..SignIns::default()
    };
    let offer = Offer::open_asking().expect("a network");
    std::fs::write(folder.join("code.txt"), offer.code()).unwrap();
    println!("code: {}", offer.code());
    loop {
        match offer.state() {
            OfferState::Asking { device, number } if !folder.join("number.txt").exists() => {
                println!("{device} asks, number {number}");
                std::fs::write(folder.join("number.txt"), &number).unwrap();
                std::thread::sleep(Duration::from_secs(4));
                let settings = nimbra_core::backup::export(&settings, Default::default()).unwrap();
                offer.give(&number, settings, &sign_ins).unwrap();
            }
            OfferState::Sent { device } => return println!("sent to {device}"),
            OfferState::Expired | OfferState::Unconfirmed { .. } => {
                println!("over: nobody took it");
                std::process::exit(1)
            }
            _ => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}
