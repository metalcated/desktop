//! The phones set up from this computer (`settings_phone.rs`), which stay paired with it: an
//! account added here later is offered for each of them, and goes to those the user picks the
//! next time Mirador is open there, on the same network (`phone_setup::Delivery`). Nothing
//! listens while nothing waits for a phone, and no password is read before the phone is there.

use std::sync::mpsc;

use super::*;
use futures::StreamExt as _;
use mirador_core::phone_setup::{
    self, Delivery, Hello, Here, OnPhone, PairedPhone, Pairing, Parcel, Reply,
};

/// How long a phone waits for this app to say what there is for it.
const SAY: Duration = Duration::from_secs(10);
/// How long until a port that was taken is tried again.
const TRY_AGAIN: Duration = Duration::from_secs(20);
/// How often it is looked at whether a phone is still waited for.
const LOOK: Duration = Duration::from_secs(60);

/// What waits for the paired phones, for as long as the app runs.
#[derive(Default)]
pub(super) struct Phones {
    delivery: Option<Delivery>,
    /// The phones it answers, by their pairings: none while nothing waits for any.
    listening: Vec<String>,
    /// Which opening it is: what comes for one before is passed over.
    round: usize,
    /// The accounts and calendars here when the user was last asked about new ones, by id.
    looked: Vec<String>,
}

#[cfg(test)]
impl Phones {
    pub(super) fn listens(&self) -> bool {
        self.delivery.is_some()
    }
}

/// An account here, or the calendars of one, that can go to a phone.
#[derive(Clone)]
pub(super) struct Item {
    pub(super) own: Here,
    pub(super) name: SharedString,
    pub(super) calendar: bool,
    /// It signs in on Google's page. That sign-in is this app's alone, so it needs one of its
    /// own on the phone.
    pub(super) google: bool,
    /// The mail account whose password its calendars use: they go with that, and by
    /// themselves only to a phone that has it.
    pub(super) mail: Option<String>,
}

impl Item {
    /// Whether a phone with `has` can be asked about it by itself.
    pub(super) fn is_asked(&self, items: &[Item], has: impl Fn(&str) -> bool) -> bool {
        self.mail.as_ref().is_none_or(|mail| {
            let mail = items.iter().find(|item| item.own.id == *mail);
            mail.is_some_and(|mail| has(&mail.own.mark))
        })
    }

    /// Google's calendars, for a phone whose Mirador can't sign in to them.
    pub(super) fn has_no_way_in(&self, google: bool) -> bool {
        self.calendar && self.google && !google
    }

    /// What the user should know of it before it goes, and whether it asks for something
    /// later.
    pub(super) fn hint(&self) -> (Option<SharedString>, bool) {
        match (self.calendar, self.google) {
            (false, false) => (None, false),
            (false, true) => (Some(t!("settings-phone-sign-in-there")), true),
            (true, false) => (Some(t!("settings-phone-calendar")), false),
            (true, true) => (Some(t!("settings-phone-calendar-sign-in-there")), true),
        }
    }
}

/// Those of `items` that `phone` can have, each by itself.
pub(super) fn items_for<'a>(items: &'a [Item], phone: &PairedPhone) -> Vec<&'a Item> {
    let has = |mark: &str| phone.has.contains(mark);
    let can = |item: &&Item| {
        has(&item.own.mark) || (item.is_asked(items, has) && !item.has_no_way_in(phone.google))
    };
    items.iter().filter(can).collect()
}

fn here(items: &[&Item]) -> Vec<Here> {
    items.iter().map(|item| item.own.clone()).collect()
}

/// A new account for one phone, in the question whether to send it.
#[derive(Clone)]
pub(super) struct NewForPhone {
    phone: String,
    phone_name: SharedString,
    item: Item,
    pub(super) on: bool,
}

/// What a phone that came is answered with: the accounts, by id, and the way to read them.
struct Packed {
    ids: Vec<String>,
    port: u16,
    make: Box<dyn FnOnce() -> anyhow::Result<settings_window::ForPhone> + Send>,
}

enum Knock {
    Came(String, Hello, mpsc::Sender<Option<Packed>>),
    Kept(String, Hello, Vec<String>),
}

/// The delivery's side of the app, on the threads its phones are answered on.
struct Door {
    app: futures::channel::mpsc::UnboundedSender<Knock>,
    /// What each phone was given, by its pairing.
    given: std::sync::Mutex<HashMap<String, Vec<String>>>,
}

impl Door {
    fn given(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<String>>> {
        let given = self.given.lock();
        given.unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Reply for Door {
    fn parcel(&self, pairing: &str, hello: &Hello) -> Option<Parcel> {
        let (answer, packed) = mpsc::channel();
        let came = Knock::Came(pairing.into(), hello.clone(), answer);
        self.app.unbounded_send(came).ok()?;
        let packed = packed.recv_timeout(SAY).ok()??;
        match (packed.make)() {
            Ok((settings, mut sign_ins, _)) => {
                // Where this computer is may be new for the phone.
                sign_ins.pairing = Pairing::again(pairing, packed.port).ok().flatten();
                self.given().insert(pairing.into(), packed.ids);
                Some(Parcel { settings, sign_ins })
            }
            Err(error) => {
                eprintln!("mirador: a phone's new accounts could not be read: {error:#}");
                None
            }
        }
    }

    fn kept(&self, pairing: &str, hello: &Hello) {
        let given = self.given().remove(pairing).unwrap_or_default();
        let kept = Knock::Kept(pairing.into(), hello.clone(), given);
        self.app.unbounded_send(kept).ok();
    }
}

impl Mirador {
    /// Follows what changes here for as long as the app runs: an account that comes or goes,
    /// and what waits for a phone.
    pub(super) fn watch_phones(&mut self, cx: &mut Context<Self>) {
        cx.observe_self(|this, cx| this.tend_phones(cx)).detach();
        let desk = self.calendar.desk.clone();
        cx.observe(&desk, |this, _, cx| this.tend_phones(cx))
            .detach();
        self.tend_phones(cx);
    }

    /// Everything here that can go to a phone: the accounts, then the calendars that are not
    /// on this computer alone.
    pub(super) fn phone_items(&self, cx: &App) -> Vec<Item> {
        if self.is_demo() {
            return sample_items();
        }
        let accounts = self.settings.accounts.iter().map(|account| Item {
            own: Here {
                id: account.id.clone(),
                mark: phone_setup::mail_mark(&account.email),
            },
            name: account.email.clone().into(),
            calendar: false,
            google: account.kind() == AccountKind::Gmail,
            mail: None,
        });
        let calendars = self.calendar.desk.read(cx).offered_to_phone();
        let calendars = calendars.into_iter().map(|calendar| Item {
            own: Here {
                id: calendar.id,
                mark: calendar.mark,
            },
            name: calendar.name.into(),
            calendar: true,
            google: calendar.google,
            mail: calendar.mail,
        });
        accounts.chain(calendars).collect()
    }

    /// The phones paired with this computer.
    pub(super) fn paired_phones(&self) -> Vec<PairedPhone> {
        match self.is_demo() {
            true => sample_phones(),
            false => self.settings.paired_phones.clone(),
        }
    }

    fn tend_phones(&mut self, cx: &mut Context<Self>) {
        if self.is_demo() {
            return;
        }
        if !self.settings.paired_phones.is_empty() {
            self.ask_about_new(cx);
        }
        self.listen_for_phones(cx);
    }

    /// Asks about the accounts that are new here, once each: which phones are to have them.
    fn ask_about_new(&mut self, cx: &mut Context<Self>) {
        if self.modal_open() {
            return;
        }
        let desk = self.calendar.desk.read(cx);
        let accounts = self.settings.accounts.iter().map(|account| &account.id);
        let calendars = desk.book().sources().iter().map(|source| &source.id);
        if self
            .phones
            .looked
            .iter()
            .eq(accounts.clone().chain(calendars.clone()))
        {
            return;
        }
        self.phones.looked = accounts.chain(calendars).cloned().collect();
        let all_here = desk.ready();
        let items = self.phone_items(cx);
        let everything = here(&items.iter().collect::<Vec<_>>());
        let mut gone = false;
        let mut new = Vec::new();
        for phone in &mut self.settings.paired_phones {
            // Before the calendars were read they only seem to be gone.
            gone |= all_here && phone.forget_gone(&everything);
            for item in items_for(&items, phone) {
                if phone.stands(&item.own) == OnPhone::New {
                    new.push(NewForPhone {
                        phone: phone.id.clone(),
                        phone_name: phone.name.clone().into(),
                        item: item.clone(),
                        on: true,
                    });
                }
            }
        }
        if gone {
            self.save_settings(cx);
        }
        if !new.is_empty() {
            self.confirm = Some(Ask::SendToPhones(new));
            cx.notify();
        }
    }

    /// The question's answer: those switched on wait for their phone, and the others are left
    /// out, to be switched on in Settings.
    pub(super) fn answer_new(&mut self, new: Vec<NewForPhone>, cx: &mut Context<Self>) {
        let mut phones: Vec<String> = Vec::new();
        for asked in new {
            let mut paired = self.settings.paired_phones.iter_mut();
            if let Some(phone) = paired.find(|phone| phone.id == asked.phone) {
                phone.want(&asked.item.own, asked.on);
                if asked.on && !phones.contains(&phone.name) {
                    phones.push(phone.name.clone());
                }
            }
        }
        self.save_settings(cx);
        if !phones.is_empty() {
            let phones = settings_window::listed(&phones);
            self.tell(t!("settings-phone-will-go", device = phones));
        }
        cx.notify();
    }

    /// Closes the yes-or-no sheet without a yes. Whether there was one.
    pub(super) fn dismiss_confirm(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(asked) = self.confirm.take() else {
            return false;
        };
        if let Ask::SendToPhones(mut new) = asked {
            new.iter_mut().for_each(|asked| asked.on = false);
            self.answer_new(new, cx);
        }
        cx.notify();
        true
    }

    /// Whether the user wants an account on a phone, from its switch in Settings.
    pub(super) fn want_on_phone(
        &mut self,
        phone: &str,
        item: &str,
        wanted: bool,
        cx: &mut Context<Self>,
    ) {
        let items = self.phone_items(cx);
        let item = items.iter().find(|i| i.own.id == item);
        let mut phones = self.settings.paired_phones.iter_mut();
        if let (Some(item), Some(phone)) = (item, phones.find(|p| p.id == phone)) {
            phone.want(&item.own, wanted);
            self.save_settings(cx);
            cx.notify();
        }
    }

    /// Ends the pairing with a phone. What it has stays there, and it gets nothing more.
    pub(super) fn remove_phone(&mut self, id: &str, cx: &mut Context<Self>) {
        self.settings.paired_phones.retain(|phone| phone.id != id);
        self.save_settings(cx);
        let id = id.to_string();
        cx.background_executor()
            .spawn(async move { phone_setup::forget_pairing(&id) })
            .detach();
        cx.notify();
    }

    /// The pairing the phone of `hello` keeps with this computer, by id.
    pub(super) fn pairing_of(&self, hello: &Hello) -> Option<&PairedPhone> {
        let mut phones = self.settings.paired_phones.iter();
        phones.find(|phone| hello.pairings.contains(&phone.id))
    }

    /// The phone of `hello` scanned a code and was given `sent` with this pairing.
    pub(super) fn phone_scanned(
        &mut self,
        (pairing, port): (String, u16),
        hello: &Hello,
        sent: &HashSet<String>,
        cx: &mut Context<Self>,
    ) {
        let items = self.phone_items(cx);
        // Those that went with their mail are there too.
        let goes = |item: &&Item| {
            let with = item.mail.as_ref().is_some_and(|mail| sent.contains(mail));
            with || sent.contains(&item.own.id)
        };
        let sent: Vec<String> = items
            .iter()
            .filter(goes)
            .map(|i| i.own.id.clone())
            .collect();
        let could = |item: &&Item| {
            sent.contains(&item.own.id)
                || (item.is_asked(&items, |mark| hello.has.contains(mark))
                    && !item.has_no_way_in(hello.google))
        };
        let here = here(&items.iter().filter(could).collect::<Vec<_>>());
        self.settings.phone_port = Some(port);
        let phones = &mut self.settings.paired_phones;
        match phones.iter_mut().find(|phone| phone.id == pairing) {
            Some(phone) => phone.scanned(hello, &here, &sent),
            None => {
                let phone = PairedPhone::new(pairing, hello, &here, &sent);
                // A scan before it that was given up on the phone, which never came back.
                let given_up = |old: &PairedPhone| old.name == phone.name && !old.came_back;
                let old: Vec<String> = phones
                    .extract_if(.., |old| given_up(old))
                    .map(|old| old.id)
                    .collect();
                phones.push(phone);
                cx.background_executor()
                    .spawn(async move { old.iter().for_each(|id| phone_setup::forget_pairing(id)) })
                    .detach();
            }
        }
        self.save_settings(cx);
        cx.notify();
    }

    /// Answers the paired phones while anything waits for one, and none otherwise.
    fn listen_for_phones(&mut self, cx: &mut Context<Self>) {
        let phones = &self.settings.paired_phones;
        let expected = phones.iter().any(PairedPhone::is_expected);
        let ids = phones.iter().filter(|_| expected).map(|phone| &phone.id);
        if self.phones.listening.iter().eq(ids.clone()) {
            return;
        }
        let ids: Vec<String> = ids.cloned().collect();
        let paired = |id: &String| phones.iter().any(|phone| phone.id == *id);
        let removed = !self.phones.listening.iter().all(paired);
        self.phones.listening = ids.clone();
        self.phones.round += 1;
        // One that is being answered still gets its answer, unless a phone was removed.
        if let Some(before) = self.phones.delivery.take()
            && removed
        {
            before.close();
        }
        let (Some(port), false) = (self.settings.phone_port, ids.is_empty()) else {
            return;
        };
        let round = self.phones.round;
        let (app, mut knocks) = futures::channel::mpsc::unbounded();
        cx.spawn(async move |this, cx| {
            while let Some(knock) = knocks.next().await {
                let heard = this.update(cx, |this, cx| match knock {
                    Knock::Came(phone, hello, answer) => {
                        answer.send(this.phone_came(&phone, &hello, port, cx)).ok();
                    }
                    Knock::Kept(phone, hello, given) => this.phone_kept(&phone, &hello, &given, cx),
                });
                if heard.is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let mut said = false;
            loop {
                let (app, ids) = (app.clone(), ids.clone());
                let opened = cx
                    .background_executor()
                    .spawn(async move {
                        let given = Default::default();
                        Delivery::open(port, &ids, Door { app, given })
                    })
                    .await;
                let (open, wait) = match opened {
                    Ok(delivery) => (Some(delivery), LOOK),
                    // The one before it lets go of the port in a moment.
                    Err(_) if !said => (None, Duration::from_secs(1)),
                    Err(_) => (None, TRY_AGAIN),
                };
                let is_open = open.is_some();
                let current = this.update(cx, |this, _| {
                    let current = this.phones.round == round;
                    if current && is_open {
                        this.phones.delivery = open;
                    }
                    current
                });
                if !matches!(current, Ok(true)) {
                    return;
                }
                cx.background_executor().timer(wait).await;
                if is_open {
                    break;
                }
                said = true;
            }
            drop(app);
            // A phone that scanned a code and never came is not waited for all day.
            loop {
                let current = this.update(cx, |this, cx| {
                    this.listen_for_phones(cx);
                    this.phones.round == round
                });
                if !matches!(current, Ok(true)) {
                    return;
                }
                cx.background_executor().timer(LOOK).await;
            }
        })
        .detach();
    }

    /// A paired phone is here, with this: what waits for it.
    fn phone_came(
        &mut self,
        id: &str,
        hello: &Hello,
        port: u16,
        cx: &mut Context<Self>,
    ) -> Option<Packed> {
        let items = self.phone_items(cx);
        let mut phones = self.settings.paired_phones.iter_mut();
        let phone = phones.find(|phone| phone.id == id)?;
        phone.heard(hello, &here(&items.iter().collect::<Vec<_>>()));
        let ids: Vec<String> = phone.waiting.iter().cloned().collect();
        self.save_settings(cx);
        cx.notify();
        let going = ids.iter().cloned().collect();
        (!ids.is_empty()).then(|| Packed {
            ids,
            port,
            // A computer in use takes no preferences with a new account (`computers`).
            make: Box::new(self.for_phone(&going, false, cx)),
        })
    }

    /// A paired phone put away what it was `given`, and has this now.
    fn phone_kept(&mut self, id: &str, hello: &Hello, given: &[String], cx: &mut Context<Self>) {
        let items = self.phone_items(cx);
        let mut phones = self.settings.paired_phones.iter_mut();
        let Some(phone) = phones.find(|phone| phone.id == id) else {
            return;
        };
        let refused = phone.kept(hello, &here(&items.iter().collect::<Vec<_>>()), given);
        let device = phone.name.clone();
        let names = |refused_ones: bool| {
            let of = items
                .iter()
                .filter(|item| given.contains(&item.own.id))
                .filter(|item| refused.contains(&item.own.id) == refused_ones);
            let names: Vec<String> = of.map(|item| item.name.to_string()).collect();
            (!names.is_empty()).then(|| settings_window::listed(&names))
        };
        let there = names(false).map(|accounts| {
            let device = device.clone();
            t!("settings-phone-got", device = device, accounts = accounts)
        });
        let not = names(true).map(|accounts| {
            t!(
                "settings-phone-refused",
                device = device,
                accounts = accounts
            )
        });
        let says: Vec<SharedString> = there.into_iter().chain(not).collect();
        if !says.is_empty() {
            self.tell(says.join(" "));
        }
        self.save_settings(cx);
        cx.notify();
    }

    /// In the question about new accounts: each with the phone it is for, and its switch.
    pub(super) fn new_for_phones(
        &self,
        t: &Theme,
        new: &[NewForPhone],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let one = is_one(new);
        let rows = new.iter().enumerate().map(|(at, asked)| {
            // Of one account it is asked for which phones; of more, which goes where.
            let name = if one {
                asked.phone_name.clone()
            } else {
                asked.item.name.clone()
            };
            let (hint, later) = asked.item.hint();
            let detail = match (one, hint) {
                (true, hint) => hint,
                (false, None) => Some(asked.phone_name.clone()),
                (false, Some(hint)) => Some(format!("{}. {hint}", asked.phone_name).into()),
            };
            let color = if later { t.amber } else { t.text3 };
            div()
                .flex()
                .items_center()
                .gap(dp(12.))
                .px(dp(12.))
                .py(dp(9.))
                .when(at > 0, |d| d.border_t_1().border_color(t.border))
                .child(
                    div()
                        .flex_1()
                        .min_w(dp(0.))
                        .child(div().truncate().text_color(t.text).child(name.clone()))
                        .children(detail.clone().map(|detail| meta(detail, color))),
                )
                .child(
                    settings_window::switch(t, ("new-for-phone", at), asked.on)
                        .aria_label(name)
                        .when_some(detail, |d, detail| d.aria_description(detail))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Ask::SendToPhones(new)) = &mut this.confirm
                                && let Some(asked) = new.get_mut(at)
                            {
                                asked.on = !asked.on;
                            }
                            cx.notify();
                        })),
                )
        });
        div()
            .id("new-for-phones")
            .flex()
            .flex_col()
            .max_h(dp(260.))
            .overflow_y_scroll()
            .rounded(dp(12.))
            .border_1()
            .border_color(t.border)
            .children(rows)
            .into_any_element()
    }
}

/// Whether they are all the same account, for one phone each.
fn is_one(new: &[NewForPhone]) -> bool {
    let first = new.first().map(|asked| &asked.item.own.id);
    new.iter().all(|asked| Some(&asked.item.own.id) == first)
}

/// The question's title.
pub(super) fn new_title(new: &[NewForPhone]) -> SharedString {
    match new {
        [asked] => t!(
            "settings-phone-new-title",
            account = short(&asked.item.name, 40),
            device = short(&asked.phone_name, 30)
        ),
        [asked, ..] if is_one(new) => t!(
            "settings-phone-new-title-devices",
            account = short(&asked.item.name, 40)
        ),
        _ => t!("settings-phone-new-title-accounts"),
    }
}

/// The sample data's accounts: one of each kind.
fn sample_items() -> Vec<Item> {
    let item = |name: &'static str, calendar, google| Item {
        own: Here {
            id: name.into(),
            mark: phone_setup::mail_mark(name),
        },
        name: name.into(),
        calendar,
        google,
        mail: None,
    };
    vec![
        item("luan@riangle.com", false, false),
        item("luan@gmail.com", false, true),
        item("Family", true, false),
    ]
}

/// The sample data's new account, for each of its phones.
pub(super) fn sample_new() -> Vec<NewForPhone> {
    let item = sample_items().remove(0);
    let new = sample_phones().into_iter().map(|phone| NewForPhone {
        phone: phone.id,
        phone_name: phone.name.into(),
        item: item.clone(),
        on: true,
    });
    new.collect()
}

/// The sample data's phones: one that has everything, and one that something waits for.
fn sample_phones() -> Vec<PairedPhone> {
    let phone = |name: &str, has: &[&str], waiting: Option<&str>| PairedPhone {
        id: name.into(),
        name: name.into(),
        since: 1_798_329_600,
        seen: 1_798_329_600,
        has: has
            .iter()
            .map(|name| phone_setup::mail_mark(name))
            .collect(),
        google: true,
        came_back: true,
        waiting: waiting.map(str::to_string).into_iter().collect(),
        ..PairedPhone::default()
    };
    vec![
        phone(
            "Luan's iPhone",
            &["luan@riangle.com", "luan@gmail.com", "Family"],
            None,
        ),
        phone("Luan's iPad", &["luan@riangle.com"], Some("luan@gmail.com")),
    ]
}
