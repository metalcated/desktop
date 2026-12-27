//! What the tests of the calendar in its window (`calendar_tests`) need of its insides.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{AppContext as _, Context};
use nimbra_calendar::Url;
use nimbra_calendar::dav::{Request, Response, Transport};
use nimbra_calendar::event::Draft;
use nimbra_calendar::jiff::{self, Timestamp};
use nimbra_calendar::object::{Change, Scope};
use nimbra_calendar::time::When;
use nimbra_core::store::Store;

use super::desk::{Desk, kept_book};
use super::keys::{Keychain, Keys};

/// Passwords in memory: no test asks the system's keychain.
#[derive(Default)]
pub(crate) struct Passwords(Mutex<HashMap<String, String>>);

impl Passwords {
    pub(crate) fn kept(&self) -> Vec<String> {
        self.0.lock().unwrap().values().cloned().collect()
    }

    /// A mail account's password, as signing in to its mail kept it.
    pub(crate) fn keep_of_mail(&self, account: &str, password: &str) {
        let mut all = self.0.lock().unwrap();
        all.insert(format!("mail {account}"), password.into());
    }

    /// A mail account's sign-in, as Microsoft's page gave it to its mail.
    pub(crate) fn keep_microsoft_of_mail(&self, account: &str, sign_in: &str) {
        let mut all = self.0.lock().unwrap();
        all.insert(format!("microsoft {account}"), sign_in.into());
    }

    pub(crate) fn names(&self) -> Vec<String> {
        self.0.lock().unwrap().keys().cloned().collect()
    }
}

impl Keys for Passwords {
    fn password(&self, name: &str) -> anyhow::Result<Option<String>> {
        Ok(self.0.lock().unwrap().get(name).cloned())
    }

    fn keep(&self, name: &str, password: &str) -> anyhow::Result<()> {
        let mut all = self.0.lock().unwrap();
        all.insert(name.into(), password.into());
        Ok(())
    }

    fn forget(&self, name: &str) {
        self.0.lock().unwrap().remove(name);
    }

    fn of_mail(&self, account: &str) -> anyhow::Result<Option<String>> {
        self.password(&format!("mail {account}"))
    }

    fn microsoft_of_mail(&self, account: &str) -> anyhow::Result<Option<String>> {
        self.password(&format!("microsoft {account}"))
    }
}

/// Microsoft's or Google's sign-in, before the server with the calendars.
pub(crate) struct Provided {
    pub(crate) calendars: Arc<dyn Transport>,
    /// The access token it gives, for `lasts` seconds.
    pub(crate) token: &'static str,
    pub(crate) lasts: i64,
    /// The address the ID token names.
    pub(crate) email: &'static str,
    /// Each form it was sent.
    pub(crate) forms: Mutex<Vec<HashMap<String, String>>>,
    /// The sign-in was taken back.
    pub(crate) ended: std::sync::atomic::AtomicBool,
}

impl Transport for Provided {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let host = Url::parse(&request.url).unwrap();
        let host = host.host_str().unwrap();
        if !matches!(host, "login.microsoftonline.com" | "oauth2.googleapis.com") {
            return self.calendars.send(request);
        }
        let form = request.body.clone().unwrap_or_default();
        let form = url::form_urlencoded::parse(form.as_bytes()).into_owned();
        self.forms.lock().unwrap().push(form.collect());
        let answer = |status, body: serde_json::Value| Response {
            status,
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        };
        if self.ended.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(answer(400, serde_json::json!({ "error": "invalid_grant" })));
        }
        let claims = serde_json::json!({ "email": self.email }).to_string();
        let claims =
            base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, claims);
        let n = self.forms.lock().unwrap().len();
        Ok(answer(
            200,
            serde_json::json!({
                "access_token": self.token,
                "expires_in": self.lasts,
                "refresh_token": format!("refresh-{n}"),
                "id_token": format!("e30.{claims}.x"),
            }),
        ))
    }
}

impl Desk {
    /// Asks `server` in place of the network, starting now.
    pub(crate) fn ask(
        &mut self,
        server: Arc<dyn Transport>,
        passwords: Arc<Passwords>,
        cx: &mut Context<Self>,
    ) {
        self.transport = server;
        self.sign_ins.keys = passwords;
        self.reminded = Some(Timestamp::now());
        cx.notify();
    }

    /// Keeps passwords as the app does, in the tests' keychain.
    pub(crate) fn use_keychain(&mut self) {
        crate::folders::sandbox();
        self.sign_ins.keys = Arc::new(Keychain);
    }

    /// As if the app were registered with Microsoft and Google.
    pub(crate) fn register(&mut self) {
        self.sign_ins.client = |_| {
            Some(super::signin::Client {
                id: "the-app".into(),
                secret: None,
            })
        };
    }

    /// The clock says `now`.
    pub(crate) fn look(&mut self, now: Timestamp, cx: &mut Context<Self>) {
        self.tick(now, cx);
    }
}

#[test]
fn what_is_kept_on_disk_is_the_calendar_as_it_was() {
    let mut app = gpui::TestAppContext::single();
    let store = Arc::new(Store::temp());
    let desk = app.new(|_| {
        let mut desk = Desk::empty();
        desk.store = Some(store.clone());
        desk
    });
    let book = desk.update(&mut app, |desk, cx| {
        let family = desk.add_here("Family", 0x3366ff, cx);
        let gone = desk.add_here("Old", 0x3366ff, cx);
        let start = When::Day(jiff::civil::date(2026, 12, 24));
        let mut draft = Draft::new(start, When::Day(jiff::civil::date(2026, 12, 25)));
        draft.title = "Dinner".into();
        let key = desk.add(&family, &draft, cx).unwrap();
        desk.add(&gone, &draft, cx).unwrap();
        desk.remove_here(&gone, cx);
        let mut later = draft.clone();
        later.title = "Late dinner".into();
        let change = Change::Edit {
            id: None,
            scope: Scope::All,
            was: Box::new(draft),
            now: Box::new(later),
            me: None,
        };
        desk.change(&key, change, cx).unwrap();
        desk.set_shown(&family, false, cx);
        desk.book().index().clone()
    });
    app.run_until_parked();
    let until = Instant::now() + Duration::from_secs(5);
    assert!(nimbra_core::store::flush_store(&store, until));
    let kept = kept_book(&store);
    assert_eq!(kept.index(), &book);
    let [calendar] = kept.calendars() else {
        panic!("the calendar deleted is still there");
    };
    let files = kept.files(&calendar.id).expect("its events");
    assert_eq!(files.len(), 1);
    assert!(
        files
            .values()
            .all(|f| f.ics.contains("SUMMARY:Late dinner"))
    );
}
