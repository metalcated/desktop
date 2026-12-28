//! The calendars a phone set up from here gets with the mail (`settings_phone.rs`): each
//! account with its sign-in and each link, and how the user made their calendars look. Those
//! on this device alone stay here, and a Microsoft account's that sign in as its mail come
//! with that.

use std::sync::Arc;

use nimbra_calendar::book::{Calendar, Kind, Source};
use nimbra_core::phone_setup::{CalendarLook, CalendarPassword, CalendarSignIn};

use super::keys::Keys;

/// What can go to a phone, as it is now: `read` gets the sign-ins, off the main thread.
pub struct ForPhone {
    pub(super) sources: Vec<Source>,
    pub(super) calendars: Vec<Calendar>,
    pub(super) keys: Arc<dyn Keys>,
    /// This app at Microsoft, whose sign-ins work in the same app on the phone.
    pub(super) microsoft: Option<String>,
}

/// A source the user is asked about, with those of its mail account left to that.
pub struct Offered {
    pub id: String,
    pub name: String,
    /// It is signed in to on Google's page, so it has to be again on the phone.
    pub google: bool,
}

/// Those of `sources` that go by themselves.
pub(super) fn offered(sources: &[Source], calendars: &[Calendar]) -> Vec<Offered> {
    let own = sources
        .iter()
        .filter(|s| s.kind != Kind::Here && s.kind.mail().is_none());
    own.map(|source| Offered {
        id: source.id.clone(),
        name: name(source, calendars),
        google: matches!(source.kind, Kind::Google { .. }),
    })
    .collect()
}

/// What the user knows a source by. A link's own calendar may have been given another name.
fn name(source: &Source, calendars: &[Calendar]) -> String {
    let link = matches!(source.kind, Kind::Link { .. });
    let calendar = calendars.iter().find(|c| link && c.source == source.id);
    calendar.map_or(&source.name, |c| &c.name).clone()
}

impl ForPhone {
    /// The sources that go: those of `offered` not in `left_out`, and those that sign in as a
    /// mail account that goes. `mail` gives such an account's address by its id. Blocking: the
    /// keychain may ask the user.
    pub fn read(
        self,
        left_out: impl Fn(&str) -> bool,
        mail: impl Fn(&str) -> Option<String>,
    ) -> (Vec<CalendarSignIn>, Vec<CalendarLook>) {
        let ForPhone {
            sources,
            calendars,
            keys,
            microsoft,
        } = self;
        let kept = |source: &Source| match keys.password(&source.id) {
            // As Google takes it, not in the groups it shows it in.
            Ok(password) if source.kind.by_app_password() => {
                password.map(|p| p.split_whitespace().collect())
            }
            Ok(password) => password,
            Err(error) => {
                eprintln!("nimbra: a calendar's sign-in could not be read: {error:#}");
                None
            }
        };
        let (mut sign_ins, mut looks) = (Vec::new(), Vec::new());
        for source in &sources {
            let of_mail = match source.kind.mail() {
                Some(account) => match mail(account) {
                    Some(address) => Some(address),
                    None => continue,
                },
                None if left_out(&source.id) => continue,
                None => None,
            };
            let sign_in = match &source.kind {
                Kind::Here => continue,
                Kind::Link { url } => Some(CalendarSignIn::Link {
                    name: name(source, &calendars),
                    url: url.clone(),
                }),
                Kind::Dav {
                    address,
                    home,
                    user,
                    ..
                } => Some(CalendarSignIn::Dav {
                    name: source.name.clone(),
                    address: address.clone(),
                    home: home.clone(),
                    user: user.clone(),
                    emails: source.emails.clone(),
                    invites: source.invites,
                    password: match of_mail {
                        Some(address) => Some(CalendarPassword::OfMail(address)),
                        None => kept(source).map(CalendarPassword::Own),
                    },
                }),
                // It comes with its mail there; only its look goes from here.
                Kind::Microsoft { mail: Some(_), .. } => None,
                Kind::Microsoft { .. } => {
                    microsoft.as_ref().map(|client| CalendarSignIn::Microsoft {
                        emails: source.emails.clone(),
                        client: client.clone(),
                        refresh: kept(source),
                    })
                }
                Kind::Google { user, home } => Some(CalendarSignIn::Google {
                    user: user.clone(),
                    home: home.clone(),
                }),
            };
            sign_ins.extend(sign_in);
            let own = calendars.iter().filter(|c| c.source == source.id);
            looks.extend(own.map(look));
        }
        (sign_ins, looks)
    }
}

/// How a calendar looks. Its colour goes even when it is its server's: one without gets one
/// here, and would get another on the phone.
fn look(calendar: &Calendar) -> CalendarLook {
    CalendarLook {
        url: calendar.url.clone(),
        name: calendar.own_name.then(|| calendar.name.clone()),
        color: Some(calendar.color),
        hidden: !calendar.shown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::tests::Passwords;
    use nimbra_calendar::Url;
    use nimbra_calendar::book::Book;
    use nimbra_calendar::dav::Place;
    use nimbra_calendar::graph;

    /// A computer with a calendar of its own, one of each kind of account and a link.
    fn book() -> Book {
        let mut book = Book::default();
        let url = |text: &str| Url::parse(text).unwrap();
        let place = |home: &str| Place {
            home: home.into(),
            emails: vec!["jo@example.com".into()],
            invites: true,
        };
        book.add_here("Only here", 0x112233);
        let dav = url("https://dav.example/");
        book.add_dav(&dav, &place("/own/"), "jo", "Own", None);
        book.add_dav(
            &dav,
            &place("/mail/"),
            "me@work.example",
            "Work",
            Some("m1"),
        );
        let account = |email: &str| graph::Account {
            name: String::new(),
            emails: vec![email.into()],
        };
        book.add_microsoft(&account("jo@outlook.example"), None);
        book.add_microsoft(&account("me@office.example"), Some("m2"));
        book.add_google("jo@gmail.example", &place("/google/"));
        let (link, _) = book.add_link(&url("https://calendar.example/secret.ics"), "Shared");
        let shared = book.calendars().iter().find(|c| c.source == link).unwrap();
        let shared = shared.id.clone();
        book.set_name(&shared, "Family");
        book.set_color(&shared, 0x00aa55);
        book.set_shown(&shared, false);
        book
    }

    fn for_phone(book: &Book, passwords: Passwords) -> ForPhone {
        ForPhone {
            sources: book.sources().to_vec(),
            calendars: book.calendars().to_vec(),
            keys: Arc::new(passwords),
            microsoft: Some("the-app".into()),
        }
    }

    fn id(book: &Book, name: &str) -> String {
        let source = book.sources().iter().find(|s| s.name == name);
        source.expect(name).id.clone()
    }

    #[test]
    fn the_user_is_asked_about_every_source_with_a_sign_in_of_its_own() {
        let book = book();
        let offered = offered(book.sources(), book.calendars());
        let names: Vec<(&str, bool)> = offered
            .iter()
            .map(|o| (o.name.as_str(), o.google))
            .collect();
        let expected = [
            ("Own", false),
            ("jo@outlook.example", false),
            ("jo@gmail.example", true),
            ("Family", false),
        ];
        assert_eq!(names, expected);
    }

    #[test]
    fn each_goes_with_its_sign_in_and_its_look_and_what_is_only_here_stays() {
        let book = book();
        let passwords = Passwords::default();
        passwords.keep(&id(&book, "Own"), "own secret").unwrap();
        let outlook = id(&book, "jo@outlook.example");
        passwords.keep(&outlook, "refresh").unwrap();
        let mail = |id: &str| (id == "m1").then(|| "me@work.example".to_string());
        let (sign_ins, looks) = for_phone(&book, passwords).read(|_| false, mail);
        // The Microsoft account whose mail does not go is not among them either.
        let names: Vec<&str> = sign_ins.iter().map(|s| s.name()).collect();
        let expected = [
            "Own",
            "Work",
            "jo@outlook.example",
            "jo@gmail.example",
            "Family",
        ];
        assert_eq!(names, expected);
        let signed_in: Vec<bool> = sign_ins.iter().map(|s| s.is_signed_in()).collect();
        assert_eq!(signed_in, [true, true, true, false, true]);
        let password = |n: usize| match &sign_ins[n] {
            CalendarSignIn::Dav { password, .. } => password.clone(),
            _ => None,
        };
        assert!(password(0) == Some(CalendarPassword::Own("own secret".into())));
        assert!(password(1) == Some(CalendarPassword::OfMail("me@work.example".into())));
        let family = CalendarLook {
            url: "https://calendar.example/secret.ics".into(),
            name: Some("Family".into()),
            color: Some(0x00aa55),
            hidden: true,
        };
        assert_eq!(looks, [family]);
    }

    #[test]
    fn a_google_account_with_an_app_password_goes_signed_in() {
        let mut book = Book::default();
        let place = Place {
            home: "https://www.google.com/calendar/dav/jo@gmail.example/".into(),
            emails: Vec::new(),
            invites: true,
        };
        let address = Url::parse(&format!("{}user", place.home)).unwrap();
        let (source, _) = book.add_dav(&address, &place, "jo@gmail.example", "Jo", None);
        assert!(!offered(book.sources(), book.calendars())[0].google);
        let passwords = Passwords::default();
        passwords.keep(&source, "abcd efgh ijkl mnop").unwrap();
        let (sign_ins, _) = for_phone(&book, passwords).read(|_| false, |_| None);
        let [CalendarSignIn::Dav { password, .. }] = &sign_ins[..] else {
            panic!("one account");
        };
        assert!(*password == Some(CalendarPassword::Own("abcdefghijklmnop".into())));
    }

    #[test]
    fn what_is_left_out_and_what_signs_in_as_mail_left_out_do_not_go() {
        let book = book();
        let (own, link) = (id(&book, "Own"), id(&book, "Shared"));
        let left_out = |id: &str| id == own || id == link;
        let (sign_ins, looks) = for_phone(&book, Passwords::default()).read(left_out, |_| None);
        let names: Vec<&str> = sign_ins.iter().map(|s| s.name()).collect();
        assert_eq!(names, ["jo@outlook.example", "jo@gmail.example"]);
        // One whose sign-in can't be read still goes, to sign in to there.
        assert!(sign_ins.iter().all(|s| !s.is_signed_in()));
        assert!(looks.is_empty());
    }
}
