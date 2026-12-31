//! Settings › Accounts › Set up a phone or computer: a QR code that Mirador on a phone scans
//! to get the accounts that are here, signed in, over the local network
//! (`mirador_core::phone_setup`), and under it a short code to type on another computer, which
//! can't scan (`add_account/computer.rs` is that side). Neither code gives anything alone: once
//! a phone scanned it, the dialog asks whether to send, with a number that phone shows too, and
//! only a yes reads the passwords and sends. An account that signs in on Google's page goes
//! without its sign-in, which belongs to this app alone. What the phone has already is not
//! sent again. Here "phone" is said of a computer too.
//!
//! Under it are the phones that did (`phones`), with the accounts each has, waits for or is
//! not to have, and the computers this one was itself set up from (`computers`).

use std::rc::Rc;

use super::*;
use anyhow::Context as _;
use gpui::Role;
use mirador_core::phone_setup::{self, Hello, Offer, OfferState, OnPhone, PairedPhone, Pairing};
use phones::{Item, items_for};
use qrcodegen::{QrCode, QrCodeEcc};

/// How often the dialog looks at what the phone does.
const LOOK: Duration = Duration::from_millis(200);
/// The code's side, in points, with its white edge.
const CODE_SIDE: f32 = 232.;
/// The button that copies the code to type.
const COPY: &str = "phone-copy";
/// The white edge a scanner needs round a code, in modules.
const QUIET: i32 = 4;

/// The dialog, from its first code until it closes. Dropping it ends the offer.
pub(super) struct PhoneSheet {
    stage: Stage,
    /// The accounts and calendars not to send, by id.
    left_out: HashSet<String>,
    /// The phone whose choices from before `left_out` started from.
    chosen_for: Option<String>,
    /// What went wrong with the phone before, under the code.
    note: Option<SharedString>,
    /// Which code this is, from 1: what comes for one before it is passed over.
    round: usize,
}

enum Stage {
    Making,
    /// This computer is on no network a phone could reach it on.
    Failed,
    Code(Box<Code>),
}

struct Code {
    /// `None` on the sample data, which goes nowhere.
    offer: Option<Arc<Offer>>,
    drawn: Rc<Drawn>,
    /// The same offer to type on another computer, in groups of four.
    typed: Option<SharedString>,
    /// The offer's state and its seconds left, as last looked at.
    state: OfferState,
    left: u64,
    /// What the phone that asks said it has.
    hello: Hello,
    /// The pairing that goes with what is being sent, until the phone has it or not.
    pairing: Option<Sent>,
    sending: bool,
    went: Went,
}

/// What a phone did not get, to say once it has the rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct Went {
    /// The accounts and calendars that went without a sign-in, by address or name.
    pub(super) signed_out: Vec<String>,
    /// Those whose filters could not be read.
    pub(super) without_filters: Vec<String>,
}

/// A pairing on its way to a phone, with the accounts and calendars that go with it.
struct Sent {
    id: String,
    port: u16,
    /// Made for this phone just now, so it is nothing without it.
    new: bool,
    going: HashSet<String>,
}

/// How a phone's accounts are listed.
struct PhoneRow {
    id: String,
    name: SharedString,
    hint: Option<SharedString>,
    /// The hint asks for something later, and stands out.
    later: bool,
    /// Its switch, where there is a choice.
    on: Option<bool>,
}

/// A QR code to draw: for each row, where its dark runs start and how long they are, in
/// modules.
struct Drawn {
    size: i32,
    runs: Vec<(i32, i32, i32)>,
}

impl Drawn {
    fn of(text: &str) -> Option<Self> {
        let code = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
        let size = code.size();
        let mut runs = Vec::new();
        for y in 0..size {
            let mut x = 0;
            while x < size {
                let from = x;
                while code.get_module(x, y) {
                    x += 1;
                }
                if x > from {
                    runs.push((y, from, x - from));
                }
                x += 1;
            }
        }
        Some(Self { size, runs })
    }
}

/// The code, black on white in light and dark: what every camera reads. Its modules are
/// whole pixels of the screen, so no hairline shows between them.
fn code_view(drawn: Rc<Drawn>) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let scale = window.scale_factor();
            let across = f32::from(bounds.size.width) * scale;
            let module = (across / (drawn.size + 2 * QUIET) as f32).floor().max(1.);
            let edge = ((across - module * drawn.size as f32) / 2.).floor();
            let left = (f32::from(bounds.origin.x) * scale).round() + edge;
            let top = (f32::from(bounds.origin.y) * scale).round() + edge;
            let at = |n: f32| gpui::px(n / scale);
            for (y, x, long) in &drawn.runs {
                let origin =
                    gpui::point(at(left + *x as f32 * module), at(top + *y as f32 * module));
                let size = gpui::size(at(*long as f32 * module), at(module));
                window.paint_quad(gpui::fill(gpui::Bounds::new(origin, size), gpui::black()));
            }
        },
    )
    .size_full()
}

/// A code as a screen reader is to say it: each letter by itself.
fn spelled(code: &str) -> SharedString {
    let groups = code.split(' ').map(|group| {
        let letters: Vec<String> = group.chars().map(String::from).collect();
        letters.join(" ")
    });
    groups.collect::<Vec<_>>().join(", ").into()
}

/// Whole seconds as minutes and seconds: 1:43.
fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl PhoneSheet {
    fn new() -> Self {
        Self {
            stage: Stage::Making,
            left_out: HashSet::new(),
            chosen_for: None,
            note: None,
            round: 0,
        }
    }

    fn code(&self) -> Option<&Code> {
        match &self.stage {
            Stage::Code(code) => Some(code),
            Stage::Making | Stage::Failed => None,
        }
    }

    /// The phone asking now, and the number it shows.
    fn asking(&self) -> Option<(&str, &str)> {
        match &self.code()?.state {
            OfferState::Asking { device, number } => Some((device, number)),
            _ => None,
        }
    }

    /// What the dialog says of each of `items` to the phone that asks: those it has, those it
    /// can't have, and the others with their switch. Calendars that go with their mail are
    /// left to that.
    fn rows(&self, items: &[Item]) -> Vec<PhoneRow> {
        let Some(hello) = self.code().map(|code| &code.hello) else {
            return Vec::new();
        };
        let has = |mark: &str| hello.has.contains(mark);
        let shown = items.iter().filter(|item| item.is_asked(items, has));
        let rows = shown.map(|item| {
            let there = has(&item.own.mark);
            let (hint, later) = if there {
                (Some(t!("settings-phone-there")), false)
            } else if item.has_no_way_in(hello.google) {
                (Some(t!("settings-phone-no-google-calendar")), true)
            } else {
                item.hint()
            };
            let choice = !there && !item.has_no_way_in(hello.google);
            PhoneRow {
                id: item.own.id.clone(),
                name: item.name.clone(),
                hint,
                later,
                on: choice.then(|| !self.left_out.contains(&item.own.id)),
            }
        });
        rows.collect()
    }

    /// The accounts and calendars that go with a yes now, by id.
    fn going(&self, items: &[Item]) -> HashSet<String> {
        let on = self
            .rows(items)
            .into_iter()
            .filter(|row| row.on == Some(true));
        on.map(|row| row.id).collect()
    }

    fn sending(&self) -> bool {
        self.code().is_some_and(|code| code.sending)
    }

    /// The code to type, while it is shown.
    fn shown_typed(&self) -> Option<&SharedString> {
        let code = self.code()?;
        let waits = code.state == OfferState::Waiting;
        code.typed.as_ref().filter(|_| waits)
    }

    /// What its button at the right does: `None` where it has only the one that closes it.
    fn action(&self) -> Option<Action> {
        match &self.stage {
            Stage::Making => None,
            Stage::Failed => Some(Action::NewCode(t!("settings-phone-try-again"))),
            Stage::Code(code) => match code.state {
                OfferState::Asking { .. } => Some(Action::Send),
                OfferState::Expired | OfferState::Unconfirmed { .. } => {
                    Some(Action::NewCode(t!("settings-phone-new-code")))
                }
                OfferState::Waiting | OfferState::Sent { .. } => None,
            },
        }
    }

    /// The button that closes it: Cancel, Don't send while a phone asks, or Done after.
    fn close_label(&self) -> SharedString {
        match self.code().map(|code| &code.state) {
            Some(OfferState::Asking { .. }) => t!("settings-phone-dont-send"),
            Some(OfferState::Sent { .. } | OfferState::Unconfirmed { .. }) => {
                t!("settings-phone-done")
            }
            _ => t!("settings-cancel"),
        }
    }
}

/// What the tests read of it.
#[cfg(test)]
impl PhoneSheet {
    /// The code a phone would scan.
    pub(super) fn text(&self) -> Option<String> {
        let offer = self.code()?.offer.as_ref()?;
        Some(offer.code().to_string())
    }

    /// The code another computer's user would type.
    pub(super) fn typed(&self) -> Option<String> {
        Some(self.code()?.typed.as_ref()?.to_string())
    }

    pub(super) fn number(&self) -> Option<String> {
        self.asking().map(|(_, number)| number.to_string())
    }

    /// Once a phone has them: what it has to do without.
    pub(super) fn went(&self) -> Option<Went> {
        let code = self.code()?;
        matches!(code.state, OfferState::Sent { .. }).then(|| code.went.clone())
    }
}

enum Action {
    Send,
    NewCode(SharedString),
}

/// The sample data's dialog: a code that goes nowhere, in this state.
fn sample(state: OfferState) -> Stage {
    let drawn = Drawn::of("Mirador's sample data has no accounts to send to a phone.");
    drawn.map_or(Stage::Failed, |drawn| {
        Stage::Code(Box::new(Code {
            offer: None,
            drawn: Rc::new(drawn),
            typed: Some("K7F4 9QXM 2RTB 6HWD".into()),
            state,
            left: phone_setup::LIFETIME.as_secs(),
            hello: Hello {
                has: [phone_setup::mail_mark("luan@riangle.com")].into(),
                google: true,
                ..Hello::default()
            },
            pairing: None,
            sending: false,
            went: Went::default(),
        }))
    })
}

/// The dialog a screenshot state opens (`SCREENS`).
pub(super) fn on_screen(screen: &str) -> Option<PhoneSheet> {
    let device = "Luan's iPhone".to_string();
    let state = match screen {
        "settings-phone" => OfferState::Waiting,
        "settings-phone-ask" => OfferState::Asking {
            device,
            number: "482 913".into(),
        },
        "settings-phone-sent" => OfferState::Sent { device },
        _ => return None,
    };
    Some(PhoneSheet {
        stage: sample(state),
        ..PhoneSheet::new()
    })
}

/// The paired phone whose accounts a screenshot state shows (`SCREENS`).
pub(super) fn open_on_screen(screen: &str) -> Option<String> {
    (screen == "settings-phone-device").then(|| "Luan's iPad".to_string())
}

/// The pairing that goes with the accounts: the one the phone has (`known`), or a new one.
/// Blocking (Keychain).
fn pair(known: Option<&str>, port: Option<u16>) -> anyhow::Result<Pairing> {
    let port = match port {
        Some(port) => port,
        None => phone_setup::free_port()?,
    };
    if let Some(id) = known
        && let Some(pairing) = Pairing::again(id, port)?
    {
        return Ok(pairing);
    }
    let pairing = Pairing::new(port)?;
    phone_setup::keep_pairing(&pairing)?;
    Ok(pairing)
}

/// The phone did not get what was sent: a pairing made for it is nothing.
fn forget(sent: Sent, cx: &App) {
    if sent.new {
        cx.background_executor()
            .spawn(async move { phone_setup::forget_pairing(&sent.id) })
            .detach();
    }
}

/// A switch in the dialog, by its account's or calendar's id.
fn tick_id(account: &str) -> SharedString {
    format!("phone-account-{account}").into()
}

impl SettingsWindow {
    /// The row under the accounts, once there is one to send.
    pub(super) fn phone_row(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let setting = setting!(
            Accounts,
            "phone-setup",
            "settings-phone",
            "settings-phone-detail",
            keywords = [
                "qr", "scan", "mobile", "iphone", "ipad", "ios", "android", "tablet", "transfer",
                "mac", "pc", "windows", "linux", "laptop", "desktop", "migrate", "code", "pair"
            ],
            available = |n| !n.settings.accounts.is_empty()
        );
        if self.owner.read(cx).settings.accounts.is_empty() {
            return None;
        }
        let show = self.setting_row(t, setting, |id| {
            button(t, ButtonKind::Secondary, &t!("settings-phone-show"), None)
                .id(id)
                .a11y_button(t!("settings-phone-show"))
                .in_row(&setting.label(), &setting.detail())
                .stop(self.stops.get(id, cx), t)
                .press_soft()
                .on_click(cx.listener(|this, _, _, cx| this.open_phone_sheet(cx)))
        });
        Some(group(t, None, vec![show]))
    }

    pub(super) fn open_phone_sheet(&mut self, cx: &mut Context<Self>) {
        self.phone = Some(PhoneSheet::new());
        self.dialog_return = Some(self.stops.handle("phone-setup", cx));
        self.new_phone_code(cx);
    }

    /// A code for a phone to scan, in place of the one before, which ends.
    fn new_phone_code(&mut self, cx: &mut Context<Self>) {
        let demo = self.owner.read(cx).is_demo();
        let Some(sheet) = &mut self.phone else {
            return;
        };
        sheet.round += 1;
        sheet.stage = Stage::Making;
        sheet.note = None;
        let round = sheet.round;
        self.pending_focus = Some(self.dialog_focus.clone());
        cx.notify();
        if demo {
            sheet.stage = self::sample(OfferState::Waiting);
            return;
        }
        cx.spawn(async move |this, cx| {
            let made = cx
                .background_executor()
                .spawn(async { Offer::open_asking() })
                .await;
            let shown = this.update(cx, |this, cx| {
                let Some(sheet) = this.phone.as_mut().filter(|s| s.round == round) else {
                    return false;
                };
                cx.notify();
                let code = made.and_then(|offer| {
                    let drawn = Drawn::of(offer.code()).context("the code is too long to draw")?;
                    Ok((offer, drawn))
                });
                match code {
                    Ok((offer, drawn)) => {
                        sheet.stage = Stage::Code(Box::new(Code {
                            state: offer.state(),
                            left: offer.time_left().as_secs(),
                            typed: offer.typed().map(|code| code.to_string().into()),
                            offer: Some(Arc::new(offer)),
                            drawn: Rc::new(drawn),
                            hello: Hello::default(),
                            pairing: None,
                            sending: false,
                            went: Went::default(),
                        }));
                        true
                    }
                    Err(error) => {
                        eprintln!("mirador: no code for a phone: {error:#}");
                        sheet.stage = Stage::Failed;
                        false
                    }
                }
            });
            if !matches!(shown, Ok(true)) {
                return;
            }
            loop {
                cx.background_executor().timer(LOOK).await;
                let more = this.update(cx, |this, cx| this.look_at_phone(round, cx));
                if !matches!(more, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Takes in what the phone did since. Whether there is more to wait for.
    fn look_at_phone(&mut self, round: usize, cx: &mut Context<Self>) -> bool {
        let Some(sheet) = self.phone.as_mut().filter(|s| s.round == round) else {
            return false;
        };
        let Stage::Code(code) = &mut sheet.stage else {
            return false;
        };
        let Some(offer) = &code.offer else {
            return false;
        };
        let (state, left) = (offer.state(), offer.time_left().as_secs());
        if state != code.state {
            if matches!(state, OfferState::Asking { .. }) {
                code.hello = offer.hello().unwrap_or_default();
                // What was left out for this phone before stays so until it is switched on.
                if let Some(phone) = self.owner.read(cx).pairing_of(&code.hello)
                    && sheet.chosen_for.as_ref() != Some(&phone.id)
                {
                    sheet.chosen_for = Some(phone.id.clone());
                    sheet.left_out.extend(phone.left_out.iter().cloned());
                }
            }
            // The phone that asked is gone, or another asks: a yes was not for it.
            if let OfferState::Asking { device, .. } = &code.state
                && matches!(state, OfferState::Waiting | OfferState::Asking { .. })
            {
                code.sending = false;
                sheet.note = Some(t!("settings-phone-left", device = device));
            } else if state != OfferState::Expired {
                sheet.note = None;
            }
            code.state = state;
            // What had the keyboard may be gone with the state before: Escape still closes it.
            self.pending_focus = Some(self.dialog_focus.clone());
            cx.notify();
        } else if left != code.left {
            cx.notify();
        }
        code.left = left;
        let more = matches!(code.state, OfferState::Waiting | OfferState::Asking { .. });
        self.settle_pairing(cx);
        more
    }

    /// Once it is known whether the phone has what was sent: it is a paired one from then on,
    /// or its pairing is nothing.
    fn settle_pairing(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = &mut self.phone else {
            return;
        };
        let Stage::Code(code) = &mut sheet.stage else {
            return;
        };
        if matches!(code.state, OfferState::Asking { .. }) && code.sending {
            return;
        }
        let Some(sent) = code.pairing.take() else {
            return;
        };
        match code.state {
            OfferState::Sent { .. } | OfferState::Unconfirmed { .. } => {
                let hello = code.hello.clone();
                self.owner.update(cx, |n, cx| {
                    n.phone_scanned((sent.id, sent.port), &hello, &sent.going, cx)
                });
            }
            _ => forget(sent, cx),
        }
    }

    /// Closes the dialog, which ends the code: a phone that asks is told no.
    pub(super) fn close_phone_sheet(&mut self, cx: &mut Context<Self>) {
        // The phone may have it since the last look.
        if let Some(round) = self.phone.as_ref().map(|sheet| sheet.round) {
            self.look_at_phone(round, cx);
        }
        if let Some(Stage::Code(code)) = self.phone.as_mut().map(|sheet| &mut sheet.stage)
            && let Some(sent) = code.pairing.take()
        {
            forget(sent, cx);
        }
        self.phone = None;
        self.dialog_closed();
        cx.notify();
    }

    /// Yes to the phone that asks: the accounts ticked, their settings and their sign-ins,
    /// read now and only now.
    pub(super) fn send_to_phone(&mut self, cx: &mut Context<Self>) {
        let owner = self.owner.read(cx);
        let Some(sheet) = &mut self.phone else {
            return;
        };
        let round = sheet.round;
        let going = sheet.going(&owner.phone_items(cx));
        let Stage::Code(code) = &mut sheet.stage else {
            return;
        };
        let OfferState::Asking { number, .. } = &code.state else {
            return;
        };
        let (Some(offer), false) = (&code.offer, code.sending) else {
            return;
        };
        let (offer, number) = (offer.clone(), number.clone());
        let make = owner.for_phone(&going, code.hello.computer, cx);
        let known = owner.pairing_of(&code.hello).map(|phone| phone.id.clone());
        let port = owner.settings.phone_port;
        code.sending = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let sent = cx
                .background_executor()
                .spawn(async move {
                    let (settings, mut sign_ins, went) = make()?;
                    // Its accounts go all the same: the next scan pairs it.
                    let pairing = pair(known.as_deref(), port).inspect_err(|error| {
                        eprintln!("mirador: the phone could not be paired: {error:#}");
                    });
                    sign_ins.pairing = pairing.ok();
                    let sent = sign_ins.pairing.as_ref().map(|pairing| Sent {
                        id: pairing.id.clone(),
                        port: pairing.port,
                        new: known.as_ref() != Some(&pairing.id),
                        going,
                    });
                    // Not an error to show when the phone left meanwhile: the next look says so.
                    if let Err(error) = offer.give(&number, settings, &sign_ins)
                        && offer.state() == OfferState::Expired
                        && !offer.time_left().is_zero()
                    {
                        return Err(error);
                    }
                    anyhow::Ok((went, sent))
                })
                .await;
            this.update(cx, |this, cx| {
                let sheet = this.phone.as_mut().filter(|s| s.round == round);
                let Some(sheet) = sheet.filter(|s| s.code().is_some()) else {
                    if let Ok((_, Some(sent))) = sent {
                        forget(sent, cx);
                    }
                    return;
                };
                let Stage::Code(code) = &mut sheet.stage else {
                    return;
                };
                match sent {
                    Ok((went, sent)) => {
                        code.went = went;
                        code.pairing = sent;
                    }
                    Err(error) => {
                        code.sending = false;
                        let error = format!("{error:#}");
                        sheet.note = Some(t!("settings-phone-not-sent", error = error));
                    }
                }
                this.settle_pairing(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn tick_phone_account(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(sheet) = &mut self.phone
            && !sheet.sending()
        {
            if !sheet.left_out.remove(id) {
                sheet.left_out.insert(id.to_string());
            }
            cx.notify();
        }
    }

    /// The dialog's controls in their Tab order: each account's switch while a phone asks,
    /// then its buttons. `None` while it is closed.
    pub(super) fn phone_stops(&self, cx: &mut Context<Self>) -> Option<Vec<gpui::FocusHandle>> {
        if let Some(phone) = self.open_phone(cx) {
            let rows = paired_rows(&self.owner.read(cx).phone_items(cx), &phone);
            let mut stops = self.switches(rows, cx);
            stops.push(self.dialog_buttons[0].clone());
            return Some(stops);
        }
        let sheet = self.phone.as_ref()?;
        let mut stops = Vec::new();
        if sheet.asking().is_some() {
            stops.extend(self.switches(sheet.rows(&self.owner.read(cx).phone_items(cx)), cx));
        }
        if sheet.shown_typed().is_some() {
            stops.push(self.stops.handle(COPY, cx));
        }
        stops.push(self.dialog_buttons[0].clone());
        if sheet.action().is_some() {
            stops.push(self.dialog_buttons[1].clone());
        }
        Some(stops)
    }

    /// The dialog over the window. Escape and its button close it, a click outside does not:
    /// someone is walking over with a phone.
    pub(super) fn phone_dialog(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.phone.as_ref()?;
        let (title, detail) = match sheet.code().map(|code| (&code.state, &code.went)) {
            None if matches!(sheet.stage, Stage::Failed) => {
                (t!("settings-phone"), t!("settings-phone-failed"))
            }
            None | Some((OfferState::Waiting | OfferState::Expired, _)) => {
                (t!("settings-phone"), t!("settings-phone-how"))
            }
            Some((OfferState::Asking { device, .. }, _)) => {
                let rows = sheet.rows(&self.owner.read(cx).phone_items(cx));
                match rows.iter().any(|row| row.on.is_some()) {
                    true => (
                        t!("settings-phone-ask", device = device),
                        t!("settings-phone-ask-detail"),
                    ),
                    false => (
                        t!("settings-phone-ask-pair", device = device),
                        t!("settings-phone-ask-pair-detail"),
                    ),
                }
            }
            Some((OfferState::Sent { device }, went)) => (
                t!("settings-phone-sent", device = device),
                sent_detail(went),
            ),
            Some((OfferState::Unconfirmed { device }, _)) => (
                t!("settings-phone-unconfirmed", device = device),
                t!("settings-phone-unconfirmed-detail"),
            ),
        };
        let body = match sheet.code() {
            None if matches!(sheet.stage, Stage::Making) => {
                Some(blank_code(t, t!("settings-phone-making")))
            }
            None => None,
            Some(code) => match &code.state {
                OfferState::Waiting => Some(self.waiting(t, code, cx)),
                OfferState::Expired => Some(blank_code(t, t!("settings-phone-expired"))),
                OfferState::Asking { number, .. } => Some(self.asked(t, sheet, number, cx)),
                OfferState::Sent { .. } | OfferState::Unconfirmed { .. } => None,
            },
        };
        let close = button(t, ButtonKind::Secondary, &sheet.close_label(), None)
            .id("phone-close")
            .a11y_button(sheet.close_label())
            .map(|b| self.dialog_button(b, 0, t))
            .press_soft()
            .on_click(cx.listener(|this, _, _, cx| this.close_phone_sheet(cx)));
        let action = sheet
            .action()
            .map(|action| self.phone_action(t, sheet, action, cx));
        let note = sheet.note.clone().map(|note| {
            meta(note.clone(), t.error)
                .id("phone-note")
                .role(Role::Alert)
                .aria_live(gpui::Live::Assertive)
                .aria_label(note)
                .into_any_element()
        });
        let buttons = [close.into_any_element()].into_iter().chain(action);
        Some(self.phone_card(
            t,
            (title, detail),
            body.into_iter().chain(note).collect(),
            buttons.collect(),
            cx.listener(|this, _: &Dismiss, _, cx| this.close_phone_sheet(cx)),
        ))
    }

    /// A dialog about a phone: its title and what it says, `body`, and its buttons.
    fn phone_card(
        &self,
        t: &Theme,
        (title, detail): (SharedString, SharedString),
        body: Vec<AnyElement>,
        buttons: Vec<AnyElement>,
        close: impl Fn(&Dismiss, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        div()
            .id("phone-scrim")
            // It has the keyboard while it is up: the dialog a screen reader hears.
            .role(Role::AlertDialog)
            .aria_label(title.clone())
            .aria_description(detail.clone())
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(t.scrim)
            .occlude()
            .track_focus(&self.dialog_focus)
            .on_action(close)
            .child(
                div()
                    .id("phone-dialog")
                    .w(dp(400.))
                    .max_w(gpui::relative(0.9))
                    .max_h(gpui::relative(0.94))
                    .flex()
                    .flex_col()
                    .gap(dp(10.))
                    .p(dp(24.))
                    .rounded(dp(16.))
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.border_strong)
                    .shadow(vec![shadow(
                        c(0x000000, if t.dark { 0.6 } else { 0.2 }),
                        24.,
                        60.,
                        -10.,
                    )])
                    .own_press()
                    .child(
                        div()
                            .flex_none()
                            .text_size(dp(15.))
                            .line_height(dp(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(div().flex_none().text_color(t.text2).child(detail))
                    .when(!body.is_empty(), |card| {
                        // In a small window it scrolls, and the buttons stay in sight.
                        card.child(
                            div()
                                .id("phone-body")
                                .min_h(px(0.))
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap(dp(10.))
                                .children(
                                    body.into_iter().map(|part| div().flex_none().child(part)),
                                ),
                        )
                    })
                    .child(
                        crate::ui::dialog_buttons(None, buttons)
                            .debug_selector(|| "phone-buttons".into())
                            .flex_none()
                            .pt(dp(10.)),
                    ),
            )
            .into_any_element()
    }

    /// The code, the same to type on another computer, and how long they still work.
    fn waiting(&self, t: &Theme, code: &Code, cx: &mut Context<Self>) -> AnyElement {
        let scanned = div()
            .id("phone-code")
            .debug_selector(|| "phone-code".into())
            .role(Role::Image)
            .aria_label(t!("settings-phone-code"))
            .flex_none()
            .size(dp(CODE_SIDE))
            .rounded(dp(12.))
            .bg(gpui::white())
            .border_1()
            .border_color(t.border)
            .child(code_view(code.drawn.clone()));
        let typed = code.typed.clone().map(|typed| self.to_type(t, typed, cx));
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(dp(12.))
            .pt(dp(6.))
            .child(scanned)
            .children(typed)
            .child(meta(
                t!("settings-phone-time-left", time = clock(code.left)),
                t.text3,
            ))
            .into_any_element()
    }

    /// The code to type on another computer, with a button that copies it: a virtual machine,
    /// or a message to oneself, takes it from there.
    fn to_type(&self, t: &Theme, typed: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let how = t!("settings-phone-type");
        let copied = self.just_copied(COPY);
        let label = match copied {
            true => t!("reading-copied"),
            false => t!("menu-edit-copy"),
        };
        let copy = button(t, ButtonKind::Secondary, &label, None)
            .id(COPY)
            .a11y_button(label)
            .stop(self.stops.get(COPY, cx), t)
            .press_soft()
            .on_click({
                let typed = typed.to_string();
                cx.listener(move |this, _, _, cx| this.copy_text(COPY, typed.clone(), cx))
            });
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(dp(8.))
            .p(dp(12.))
            .rounded(dp(12.))
            .bg(t.hover)
            .child(div().text_color(t.text2).child(how))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(dp(10.))
                    .child(
                        div()
                            .id("phone-typed")
                            .debug_selector(|| "phone-typed".into())
                            .role(Role::Paragraph)
                            // Letter by letter, as it is typed.
                            .aria_label(spelled(&typed))
                            .text_size(dp(17.))
                            .line_height(dp(24.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .whitespace_nowrap()
                            .child(typed),
                    )
                    .child(copy),
            )
            .into_any_element()
    }

    /// The computers this one was set up from: accounts added there can come here.
    pub(super) fn paired_computers(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let computers = self.owner.read(cx).paired_computers();
        if computers.is_empty() {
            return None;
        }
        let rows = computers.into_iter().map(|computer| {
            let name = computers::computer_name(&computer);
            let detail = t!("computer-paired-detail");
            let id = SharedString::from(format!("computer-remove-{}", computer.id));
            let remove = t!("settings-phone-remove");
            let remove = button(t, ButtonKind::Ghost, &remove, None)
                .id(id.clone())
                .a11y_button(remove)
                .in_row(&name, &detail)
                .stop(self.stops.get(id, cx), t)
                .press_soft()
                .on_click({
                    let name = name.clone();
                    cx.listener(move |this, _, _, cx| {
                        this.ask_remove_computer(&computer.id, &name, cx)
                    })
                });
            row(t, &name, &detail, remove)
        });
        let rows = rows.collect();
        Some(group(t, Some(&t!("computer-paired")), rows))
    }

    fn ask_remove_computer(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        self.computer_removing = Some((id.to_string(), name.to_string()));
        let stop = SharedString::from(format!("computer-remove-{id}"));
        self.dialog_return = Some(self.stops.handle(stop, cx));
        self.pending_focus = Some(self.dialog_focus.clone());
        cx.notify();
    }

    pub(super) fn computer_remove_dialog(
        &self,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (_, name) = self.computer_removing.as_ref()?;
        fn close(this: &mut SettingsWindow, cx: &mut Context<SettingsWindow>) {
            this.computer_removing = None;
            this.dialog_closed();
            cx.notify();
        }
        let question = Question {
            id: "computer-remove",
            title: t!("settings-phone-remove-title", device = name),
            detail: Some(t!("computer-remove-detail")),
            confirm: t!("settings-phone-remove"),
            on_cancel: close,
            on_confirm: |this, cx| {
                if let Some((id, _)) = this.computer_removing.take() {
                    this.owner.update(cx, |n, cx| n.forget_computer(&id, cx));
                }
                close(this, cx);
            },
        };
        Some(self.question_dialog(t, question, cx))
    }

    /// Send, or a new code.
    fn phone_action(
        &self,
        t: &Theme,
        sheet: &PhoneSheet,
        action: Action,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = match &action {
            Action::Send if sheet.sending() => t!("settings-phone-sending"),
            Action::Send if sheet.going(&self.owner.read(cx).phone_items(cx)).is_empty() => {
                t!("settings-phone-pair")
            }
            Action::Send => t!("settings-phone-send"),
            Action::NewCode(label) => label.clone(),
        };
        let off = matches!(action, Action::Send) && sheet.sending();
        button(t, ButtonKind::Primary, &label, None)
            .id("phone-action")
            .a11y_button(label)
            .aria_disabled(off)
            .map(|b| self.dialog_button(b, 1, t))
            .when(off, |b| b.opacity(0.5).cursor_default())
            .when(!off, |b| b.press_soft())
            .on_click(cx.listener(move |this, _, _, cx| match action {
                Action::Send => this.send_to_phone(cx),
                Action::NewCode(_) => this.new_phone_code(cx),
            }))
            .into_any_element()
    }

    /// While a phone asks: the number it shows, and the accounts it would get, each with its
    /// switch.
    fn asked(
        &self,
        t: &Theme,
        sheet: &PhoneSheet,
        number: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = sheet.rows(&self.owner.read(cx).phone_items(cx));
        let spoken = t!("settings-phone-number", number = number);
        let tick = |this: &mut Self, id: &str, _: bool, cx: &mut Context<Self>| {
            this.tick_phone_account(id, cx)
        };
        let sends = rows.iter().any(|row| row.on.is_some());
        let rows = self.phone_accounts(t, rows, sheet.sending(), tick, cx);
        div()
            .flex()
            .flex_col()
            .min_h(dp(0.))
            .gap(dp(10.))
            .child(
                div()
                    .id("phone-number")
                    .role(Role::Status)
                    .aria_live(gpui::Live::Assertive)
                    .aria_label(spoken)
                    .flex_none()
                    .py(dp(6.))
                    .text_size(dp(30.))
                    .line_height(dp(38.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_center()
                    .child(number.to_string()),
            )
            .child(rows)
            .when(sends, |d| {
                d.child(meta(t!("settings-phone-ask-secrets"), t.text3).flex_none())
            })
            .into_any_element()
    }

    /// A list of accounts and calendars, each with its switch where there is a choice. None
    /// can be switched while they are `sending`.
    fn phone_accounts(
        &self,
        t: &Theme,
        rows: Vec<PhoneRow>,
        sending: bool,
        tick: impl Fn(&mut Self, &str, bool, &mut Context<Self>) + Copy + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = rows.into_iter().enumerate().map(|(at, row)| {
            let id = tick_id(&row.id);
            // What asks for something later stands out from what does not.
            let color = if row.later { t.amber } else { t.text3 };
            let switch = row.on.map(|on| {
                switch(t, id.clone(), on)
                    .aria_label(row.name.clone())
                    .when_some(row.hint.clone(), |d, hint| d.aria_description(hint))
                    .aria_disabled(sending)
                    .stop(self.stops.get(id, cx).round(10.5), t)
                    .when(sending, |d| d.opacity(0.5))
                    .on_click(cx.listener(move |this, _, _, cx| tick(this, &row.id, !on, cx)))
            });
            let line = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(dp(12.))
                .px(dp(12.))
                .py(dp(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w(dp(0.))
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(row.name),
                        )
                        .children(row.hint.map(|hint| meta(hint, color))),
                )
                .children(switch);
            divided(t, at > 0, line).into_any_element()
        });
        let rows: Vec<AnyElement> = rows.collect();
        div()
            .id("phone-accounts")
            .min_h(dp(0.))
            .max_h(dp(220.))
            .overflow_y_scroll()
            .rounded(dp(10.))
            .border_1()
            .border_color(t.border)
            .children(rows)
            .into_any_element()
    }

    /// The switches of `rows`, in their Tab order.
    fn switches(&self, rows: Vec<PhoneRow>, cx: &mut Context<Self>) -> Vec<gpui::FocusHandle> {
        let ids = rows.into_iter().filter(|row| row.on.is_some());
        ids.map(|row| self.stops.handle(tick_id(&row.id), cx))
            .collect()
    }

    /// The phones paired with this computer, each with what it has, its accounts and Remove.
    pub(super) fn paired_phones(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let owner = self.owner.read(cx);
        let phones = owner.paired_phones();
        if phones.is_empty() {
            return None;
        }
        let items = owner.phone_items(cx);
        let rows = phones.into_iter().map(|phone| {
            let name: SharedString = phone.name.clone().into();
            let detail = phone_detail(&items, &phone);
            let (open_id, remove_id) = (
                SharedString::from(format!("phone-open-{}", phone.id)),
                SharedString::from(format!("phone-remove-{}", phone.id)),
            );
            let (accounts, remove) = (t!("settings-phone-accounts"), t!("settings-phone-remove"));
            let open = button(t, ButtonKind::Secondary, &accounts, None)
                .id(open_id.clone())
                .a11y_button(accounts)
                .in_row(&name, &detail)
                .stop(self.stops.get(open_id, cx), t)
                .press_soft()
                .on_click({
                    let id = phone.id.clone();
                    cx.listener(move |this, _, _, cx| this.open_phone_accounts(&id, cx))
                });
            let remove = button(t, ButtonKind::Ghost, &remove, None)
                .id(remove_id.clone())
                .a11y_button(remove)
                .in_row(&name, &detail)
                .stop(self.stops.get(remove_id, cx), t)
                .press_soft()
                .on_click({
                    let (id, name) = (phone.id.clone(), phone.name.clone());
                    cx.listener(move |this, _, _, cx| this.ask_remove_phone(&id, &name, cx))
                });
            let buttons = div().flex().gap(dp(8.)).child(remove).child(open);
            row(t, &name, &detail, buttons)
        });
        let rows = rows.collect();
        Some(group(t, Some(&t!("settings-phone-devices")), rows))
    }

    /// The paired phone whose accounts are shown.
    fn open_phone(&self, cx: &App) -> Option<PairedPhone> {
        let id = self.phone_open.as_ref()?;
        let phones = self.owner.read(cx).paired_phones();
        phones.into_iter().find(|phone| phone.id == *id)
    }

    fn open_phone_accounts(&mut self, id: &str, cx: &mut Context<Self>) {
        self.phone_open = Some(id.to_string());
        let stop = SharedString::from(format!("phone-open-{id}"));
        self.dialog_return = Some(self.stops.handle(stop, cx));
        self.pending_focus = Some(self.dialog_focus.clone());
        cx.notify();
    }

    fn close_phone_accounts(&mut self, cx: &mut Context<Self>) {
        self.phone_open = None;
        self.dialog_closed();
        cx.notify();
    }

    /// A paired phone's accounts: what it has, and a switch for each of the others. A switch
    /// counts at once, and what is switched on goes when the phone comes.
    pub(super) fn phone_accounts_dialog(
        &self,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let phone = self.open_phone(cx)?;
        let rows = paired_rows(&self.owner.read(cx).phone_items(cx), &phone);
        let choice = rows.iter().any(|row| row.on.is_some());
        let detail = match choice {
            true => t!("settings-phone-device-detail"),
            false => t!("settings-phone-device-all"),
        };
        let tick = |this: &mut Self, id: &str, on: bool, cx: &mut Context<Self>| {
            if let Some(phone) = this.phone_open.clone() {
                this.owner
                    .update(cx, |n, cx| n.want_on_phone(&phone, id, on, cx));
                cx.notify();
            }
        };
        let list = self.phone_accounts(t, rows, false, tick, cx);
        let note = choice.then(|| {
            meta(t!("settings-phone-device-secrets"), t.text3)
                .flex_none()
                .into_any_element()
        });
        let done = button(t, ButtonKind::Secondary, &t!("settings-phone-done"), None)
            .id("phone-close")
            .a11y_button(t!("settings-phone-done"))
            .map(|b| self.dialog_button(b, 0, t))
            .press_soft()
            .on_click(cx.listener(|this, _, _, cx| this.close_phone_accounts(cx)));
        Some(self.phone_card(
            t,
            (phone.name.clone().into(), detail),
            [list].into_iter().chain(note).collect(),
            vec![done.into_any_element()],
            cx.listener(|this, _: &Dismiss, _, cx| this.close_phone_accounts(cx)),
        ))
    }

    fn ask_remove_phone(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        self.phone_removing = Some((id.to_string(), name.to_string()));
        let stop = SharedString::from(format!("phone-remove-{id}"));
        self.dialog_return = Some(self.stops.handle(stop, cx));
        self.pending_focus = Some(self.dialog_focus.clone());
        cx.notify();
    }

    pub(super) fn phone_remove_dialog(
        &self,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (_, name) = self.phone_removing.as_ref()?;
        fn close(this: &mut SettingsWindow, cx: &mut Context<SettingsWindow>) {
            this.phone_removing = None;
            this.dialog_closed();
            cx.notify();
        }
        let question = Question {
            id: "phone-remove",
            title: t!("settings-phone-remove-title", device = name),
            detail: Some(t!("settings-phone-remove-detail")),
            confirm: t!("settings-phone-remove"),
            on_cancel: close,
            on_confirm: |this, cx| {
                if let Some((id, _)) = this.phone_removing.take() {
                    this.owner.update(cx, |n, cx| n.remove_phone(&id, cx));
                }
                close(this, cx);
            },
        };
        Some(self.question_dialog(t, question, cx))
    }
}

/// What a paired phone's dialog says of each account.
fn paired_rows(items: &[Item], phone: &PairedPhone) -> Vec<PhoneRow> {
    let rows = items_for(items, phone).into_iter().map(|item| {
        let stands = phone.stands(&item.own);
        let (hint, later) = match stands {
            OnPhone::There => (Some(t!("settings-phone-there")), false),
            OnPhone::Waiting => (Some(t!("settings-phone-waits")), false),
            OnPhone::LeftOut | OnPhone::New => item.hint(),
        };
        PhoneRow {
            id: item.own.id.clone(),
            name: item.name.clone(),
            hint,
            later,
            on: (stands != OnPhone::There).then_some(stands == OnPhone::Waiting),
        }
    });
    rows.collect()
}

/// What a paired phone has, what waits for it, and since when it is paired.
fn phone_detail(items: &[Item], phone: &PairedPhone) -> SharedString {
    let items = items_for(items, phone);
    let count = |stands: OnPhone| {
        let such = items
            .iter()
            .filter(|item| phone.stands(&item.own) == stands);
        such.count()
    };
    let there = count(OnPhone::There);
    let mut says = vec![match there == items.len() {
        true => t!("settings-phone-has-all"),
        false => t!("settings-phone-has", n = there, all = items.len()),
    }];
    let waiting = count(OnPhone::Waiting);
    if waiting > 0 {
        says.push(t!("settings-phone-waiting", n = waiting));
    }
    let since = crate::when::millis(phone.since * 1000, crate::when::DAY_MONTH_YEAR);
    says.push(t!("settings-phone-since", date = since));
    says.join(" ").into()
}

/// The code's place without a code: what is so instead.
fn blank_code(t: &Theme, says: SharedString) -> AnyElement {
    div()
        .flex()
        .justify_center()
        .pt(dp(6.))
        .child(
            div()
                .id("phone-no-code")
                .role(Role::Status)
                .aria_live(gpui::Live::Polite)
                .aria_label(says.clone())
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(dp(CODE_SIDE))
                .p(dp(20.))
                .rounded(dp(12.))
                .bg(t.hover)
                .border_1()
                .border_color(t.border)
                .text_center()
                .text_color(t.text2)
                .child(says),
        )
        .into_any_element()
}

/// What is left to do once the phone has them.
fn sent_detail(went: &Went) -> SharedString {
    let list = settings_backup::listed;
    let mut says = vec![t!("settings-phone-sent-detail")];
    if !went.signed_out.is_empty() {
        let accounts = list(&went.signed_out);
        says.push(t!("settings-phone-sent-sign-in", accounts = accounts));
    }
    if !went.without_filters.is_empty() {
        let accounts = list(&went.without_filters);
        says.push(t!(
            "settings-phone-sent-without-filters",
            accounts = accounts
        ));
    }
    says.join(" ").into()
}
