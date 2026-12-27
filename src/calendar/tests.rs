//! What the tests of the calendar in its window (`calendar_tests`) need of its insides.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{AppContext as _, Context};
use nimbra_calendar::dav::Transport;
use nimbra_calendar::event::Draft;
use nimbra_calendar::jiff::{self, Timestamp};
use nimbra_calendar::object::{Change, Scope};
use nimbra_calendar::time::When;
use nimbra_core::store::Store;

use super::desk::{Desk, Keys, kept_book};

/// Passwords in memory: no test asks the system's keychain.
#[derive(Default)]
pub(crate) struct Passwords(Mutex<HashMap<String, String>>);

impl Passwords {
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
        self.keys = passwords;
        self.reminded = Some(Timestamp::now());
        cx.notify();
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
