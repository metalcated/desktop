//! The calendars that come from another computer with its accounts (`computers.rs`): each
//! account with its sign-in and each link, and how the user made their calendars look there.
//! What is here already stays as it is. `phone` is the side that sends them.

use gpui::Context;
use mirador_calendar::Url;
use mirador_calendar::book::{Kind, Source};
use mirador_calendar::dav::{self, Place};
use mirador_calendar::{book, graph};
use mirador_core::accounts::Kind as MailKind;
use mirador_core::phone_setup::{CalendarLook, CalendarPassword, CalendarSignIn};
use mirador_core::settings::AccountRef;

use super::desk::Desk;
use super::signin::Provider;

/// The https address `text` is, if it is one: a sign-in goes to no other.
fn https(text: &str) -> Option<Url> {
    Url::parse(text).ok().filter(|url| url.scheme() == "https")
}

impl Desk {
    /// Adds the calendars another computer gave, once the mail accounts that came with them
    /// are in `accounts` and their sign-ins kept. The names of those that need signing in to
    /// first.
    pub fn keep_from_computer(
        &mut self,
        accounts: &[AccountRef],
        calendars: &[CalendarSignIn],
        looks: Vec<CalendarLook>,
        cx: &mut Context<Self>,
    ) -> Vec<String> {
        if !self.ready() {
            // None can be added now: they are said to be missing, not lost without a word.
            return calendars.iter().map(|c| c.name().to_string()).collect();
        }
        if calendars.is_empty() && looks.is_empty() {
            return Vec::new();
        }
        let here = |look: &CalendarLook| self.book().calendars().iter().any(|c| c.url == look.url);
        let new: Vec<CalendarLook> = looks.into_iter().filter(|look| !here(look)).collect();
        self.looks
            .retain(|look| !new.iter().any(|other| other.url == look.url));
        self.looks.extend(new);
        self.looks_unsaved = true;
        let mut signed_out = Vec::new();
        for calendar in calendars {
            if self.keep_one(accounts, calendar, cx) == Some(false) {
                signed_out.push(calendar.name().to_string());
            }
        }
        // A link's calendar is here before it was ever read.
        self.put_looks(cx);
        signed_out
    }

    fn has(&self, same: impl Fn(&Kind) -> bool) -> bool {
        let mut all = self.book().sources().iter();
        all.any(|source: &Source| same(&source.kind))
    }

    /// Whether it can be read without signing in to it; `None` when it was not added.
    fn keep_one(
        &mut self,
        accounts: &[AccountRef],
        given: &CalendarSignIn,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let (id, dirty, secret, way_in) = match given {
            CalendarSignIn::Dav {
                name,
                address,
                home,
                user,
                emails,
                invites,
                password,
            } => {
                let same = |kind: &Kind| matches!(kind, Kind::Dav { home: h, user: u, .. } if h == home && u == user);
                let address = https(address)?;
                https(home)?;
                if self.has(same) {
                    return None;
                }
                let (mail, secret) = match password {
                    None => (None, None),
                    Some(CalendarPassword::Own(password)) => (None, Some(password.clone())),
                    Some(CalendarPassword::OfMail(email)) => {
                        let account = accounts.iter().find(|a| {
                            a.kind() == MailKind::Imap
                                && a.email.trim().eq_ignore_ascii_case(email.trim())
                        })?;
                        (Some(account.id.as_str()), None)
                    }
                };
                let place = Place {
                    home: home.clone(),
                    emails: emails.clone(),
                    invites: *invites,
                };
                let (id, dirty) = self.book_mut().add_dav(&address, &place, user, name, mail);
                let way_in = secret.is_some() || mail.is_some();
                (id, dirty, secret, way_in)
            }
            CalendarSignIn::Microsoft {
                emails,
                client,
                refresh,
            } => {
                let ours = (self.sign_ins.client)(Provider::Microsoft)?;
                if !ours.id.eq_ignore_ascii_case(client)
                    || emails.is_empty()
                    || self.book().microsoft(emails).is_some()
                {
                    return None;
                }
                let account = graph::Account {
                    name: String::new(),
                    emails: emails.clone(),
                };
                let (id, dirty) = self.book_mut().add_microsoft(&account, None);
                (id, dirty, refresh.clone(), refresh.is_some())
            }
            CalendarSignIn::Google { user, home } => {
                let same = |kind: &Kind| matches!(kind, Kind::Google { user: u, .. } if u.eq_ignore_ascii_case(user));
                let googles = Url::parse(book::GOOGLE).ok()?.origin();
                if !self.provider(Provider::Google)
                    || self.has(same)
                    || https(home)?.origin() != googles
                {
                    return None;
                }
                let place = Place {
                    home: home.clone(),
                    emails: Vec::new(),
                    invites: true,
                };
                let (id, dirty) = self.book_mut().add_google(user, &place);
                (id, dirty, None, false)
            }
            CalendarSignIn::Link { name, url } => {
                let url = dav::feed_address(url)?;
                let same = |kind: &Kind| matches!(kind, Kind::Link { url: u } if u == url.as_str());
                if self.has(same) {
                    return None;
                }
                let (id, dirty) = self.book_mut().add_link(&url, name);
                (id, dirty, None, true)
            }
        };
        self.added(&id, dirty, secret, cx);
        Some(way_in)
    }

    /// Gives the calendars that are here by now the look they had on the other computer, each
    /// once: a change made here since stays.
    pub(super) fn put_looks(&mut self, cx: &mut Context<Self>) {
        let mut found = Vec::new();
        let calendars = self.book().calendars();
        let looks = self.looks.clone().into_iter().filter(|look| {
            let calendar = calendars.iter().find(|c| c.url == look.url);
            found.extend(calendar.map(|c| (c.id.clone(), look.clone())));
            calendar.is_none()
        });
        let looks: Vec<CalendarLook> = looks.collect();
        if found.is_empty() {
            return;
        }
        self.looks = looks;
        self.looks_unsaved = true;
        for (id, look) in found {
            if let Some(name) = &look.name {
                self.set_name(&id, name, cx);
            }
            if let Some(color) = look.color {
                self.set_color(&id, color & 0xff_ffff, cx);
            }
            if look.hidden {
                self.set_shown(&id, false, cx);
            }
        }
        self.write();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::phone::ForPhone;
    use crate::calendar::tests::Passwords;
    use mirador_calendar::book::Book;
    use mirador_calendar::fake::Fake;
    use std::sync::Arc;

    fn mail(id: &str, email: &str) -> AccountRef {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "email": email,
            "servers": {
                "username": email,
                "imap": { "host": "imap.example", "port": 993, "security": "tls" },
                "smtp": { "host": "smtp.example", "port": 465, "security": "tls" },
            },
        }))
        .expect("an account")
    }

    /// What a computer with one of each kind sends.
    fn sent() -> (Vec<CalendarSignIn>, Vec<CalendarLook>) {
        let mut book = Book::default();
        let place = |home: &str| Place {
            home: format!("https://dav.example{home}"),
            emails: vec!["jo@example.com".into()],
            invites: true,
        };
        let dav = Url::parse("https://dav.example/").unwrap();
        let (own, _) = book.add_dav(&dav, &place("/own/"), "jo", "Own", None);
        book.add_dav(
            &dav,
            &place("/mail/"),
            "me@work.example",
            "Work",
            Some("m1"),
        );
        book.add_dav(&dav, &place("/lost/"), "lost", "Lost", None);
        let link = Url::parse("https://calendar.example/secret.ics").unwrap();
        let (link, _) = book.add_link(&link, "Shared");
        let shared = book.calendars().iter().find(|c| c.source == link).unwrap();
        let shared = shared.id.clone();
        book.set_name(&shared, "Family");
        book.set_color(&shared, 0x00aa55);
        book.set_shown(&shared, false);
        let passwords = Passwords::default();
        super::super::keys::Keys::keep(&passwords, &own, "own secret").unwrap();
        let sends = ForPhone {
            sources: book.sources().to_vec(),
            calendars: book.calendars().to_vec(),
            keys: Arc::new(passwords),
            microsoft: None,
        };
        sends.read(|_| true, |_| Some("me@work.example".into()))
    }

    #[gpui::test]
    fn each_comes_with_its_sign_in_and_its_look_and_only_once(cx: &mut gpui::TestAppContext) {
        let desk = cx.update(|cx| Desk::start(false, cx));
        let passwords = Arc::new(Passwords::default());
        passwords.keep_of_mail("here1", "mail secret");
        let server = Arc::new(Fake::new(Default::default()));
        let (calendars, looks) = sent();
        let accounts = [mail("here1", "Me@Work.example")];
        let signed_out = desk.update(cx, |desk, cx| {
            desk.ask(server, passwords.clone(), cx);
            desk.keep_from_computer(&accounts, &calendars, looks.clone(), cx)
        });
        cx.run_until_parked();
        // The one whose password could not be read there is here, to sign in to.
        assert_eq!(signed_out, ["Lost"]);
        let names = |desk: &Desk| -> Vec<String> {
            let sources = desk.book().sources().iter();
            sources.map(|s| s.name.clone()).collect()
        };
        desk.read_with(cx, |desk, _| {
            // A link is under the name its calendar had there.
            assert_eq!(names(desk), ["Own", "Work", "Lost", "Family"]);
            // The mail account is this computer's, under the id it has here.
            assert_eq!(desk.book().sources()[1].kind.mail(), Some("here1"));
            let own = &desk.book().sources()[0].id;
            assert!(passwords.names().contains(own));
            let family = desk.book().calendars().iter().find(|c| c.name == "Family");
            let family = family.expect("the link's calendar");
            assert_eq!((family.color, family.shown), (0x00aa55, false));
        });
        // Changed here, it stays so, and the same given again adds nothing.
        desk.update(cx, |desk, cx| {
            let family = desk.book().calendars().iter().find(|c| c.name == "Family");
            let family = family.unwrap().id.clone();
            desk.set_shown(&family, true, cx);
            let again = desk.keep_from_computer(&accounts, &calendars, looks, cx);
            assert!(again.is_empty());
            assert_eq!(names(desk).len(), 4);
            assert!(
                desk.book()
                    .calendars()
                    .iter()
                    .any(|c| c.id == family && c.shown)
            );
        });
    }

    #[gpui::test]
    fn a_sign_in_goes_to_no_address_without_encryption(cx: &mut gpui::TestAppContext) {
        let desk = cx.update(|cx| Desk::start(false, cx));
        let dav = |address: &str, home: &str| CalendarSignIn::Dav {
            name: "Work".into(),
            address: address.into(),
            home: home.into(),
            user: "jo".into(),
            emails: Vec::new(),
            invites: false,
            password: Some(CalendarPassword::Own("secret".into())),
        };
        let given = [
            dav("http://dav.example/", "https://dav.example/jo/"),
            dav("https://dav.example/", "http://dav.example/jo/"),
            CalendarSignIn::Google {
                user: "jo@gmail.example".into(),
                home: "https://not-google.example/".into(),
            },
            // Its mail account did not come.
            CalendarSignIn::Dav {
                name: "Mail".into(),
                address: "https://dav.example/".into(),
                home: "https://dav.example/mail/".into(),
                user: "me@gone.example".into(),
                emails: Vec::new(),
                invites: false,
                password: Some(CalendarPassword::OfMail("me@gone.example".into())),
            },
        ];
        desk.update(cx, |desk, cx| {
            desk.keep_from_computer(&[], &given, Vec::new(), cx);
            assert!(desk.book().sources().is_empty());
        });
    }
}
