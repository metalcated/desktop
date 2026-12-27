//! Settings › Accounts › Set up your phone: a QR code that Nimbra on a phone scans to get
//! the accounts that are here, signed in, over the local network
//! (`nimbra_core::phone_setup`). The code alone gives nothing: once a phone scanned it, the
//! dialog asks whether to send, with a number that phone shows too, and only a yes reads the
//! passwords and sends. An account that signs in on Google's page goes without its sign-in,
//! which belongs to this app alone.

use std::rc::Rc;

use super::*;
use anyhow::Context as _;
use gpui::Role;
use nimbra_core::accounts::Kind;
use nimbra_core::phone_setup::{self, Offer, OfferState};
use qrcodegen::{QrCode, QrCodeEcc};

/// How often the dialog looks at what the phone does.
const LOOK: Duration = Duration::from_millis(200);
/// The code's side, in points, with its white edge.
const CODE_SIDE: f32 = 232.;
/// The white edge a scanner needs round a code, in modules.
const QUIET: i32 = 4;

/// The dialog, from its first code until it closes. Dropping it ends the offer.
pub(super) struct PhoneSheet {
    stage: Stage,
    /// The accounts and calendars not to send, by id.
    left_out: HashSet<String>,
    /// What went wrong with the phone before, under the code.
    note: Option<SharedString>,
    /// Which code this is, from 1: what comes for one before it is passed over.
    round: usize,
}

enum Stage {
    Making,
    /// This computer is on no network a phone could reach it on.
    Failed,
    Code(Code),
}

struct Code {
    /// `None` on the sample data, which goes nowhere.
    offer: Option<Arc<Offer>>,
    drawn: Rc<Drawn>,
    /// The offer's state and its seconds left, as last looked at.
    state: OfferState,
    left: u64,
    sending: bool,
    went: Went,
}

/// What a phone did not get, to say once it has the rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Went {
    /// The accounts and calendars that went without a sign-in, by address or name.
    pub(super) signed_out: Vec<String>,
    /// Those whose filters could not be read.
    pub(super) without_filters: Vec<String>,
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

/// Whole seconds as minutes and seconds: 1:43.
fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// An account, or the calendars of one, that the dialog asks about.
struct Asked {
    id: String,
    name: SharedString,
    calendar: bool,
    /// It signs in on Google's page. That sign-in is this app's alone, so it needs one of its
    /// own on the phone.
    google: bool,
}

impl PhoneSheet {
    fn new() -> Self {
        Self {
            stage: Stage::Making,
            left_out: HashSet::new(),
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

    fn sending(&self) -> bool {
        self.code().is_some_and(|code| code.sending)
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
    let drawn = Drawn::of("Nimbra's sample data has no accounts to send to a phone.");
    drawn.map_or(Stage::Failed, |drawn| {
        Stage::Code(Code {
            offer: None,
            drawn: Rc::new(drawn),
            state,
            left: phone_setup::LIFETIME.as_secs(),
            sending: false,
            went: Went::default(),
        })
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

/// What the sample data's dialog asks about: one of each kind.
fn sample_accounts() -> Vec<Asked> {
    let asked = |name: &'static str, calendar, google| Asked {
        id: name.into(),
        name: name.into(),
        calendar,
        google,
    };
    vec![
        asked("luan@riangle.com", false, false),
        asked("luan@gmail.com", false, true),
        asked("Family", true, false),
    ]
}

/// Everything the dialog asks about: the accounts, then the calendars with a sign-in of their
/// own.
fn offered(n: &Nimbra, cx: &App) -> Vec<Asked> {
    if n.is_demo() {
        return sample_accounts();
    }
    let accounts = n.settings.accounts.iter().map(|account| Asked {
        id: account.id.clone(),
        name: account.email.clone().into(),
        calendar: false,
        google: account.kind() == Kind::Gmail,
    });
    let calendars = n.calendar.desk.read(cx).offered_to_phone();
    let calendars = calendars.into_iter().map(|calendar| Asked {
        id: calendar.id,
        name: calendar.name.into(),
        calendar: true,
        google: calendar.google,
    });
    accounts.chain(calendars).collect()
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
                "qr", "scan", "mobile", "iphone", "ipad", "ios", "android", "tablet", "transfer"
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
                        sheet.stage = Stage::Code(Code {
                            state: offer.state(),
                            left: offer.time_left().as_secs(),
                            offer: Some(Arc::new(offer)),
                            drawn: Rc::new(drawn),
                            sending: false,
                            went: Went::default(),
                        });
                        true
                    }
                    Err(error) => {
                        eprintln!("nimbra: no code for a phone: {error:#}");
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
        matches!(code.state, OfferState::Waiting | OfferState::Asking { .. })
    }

    /// Closes the dialog, which ends the code: a phone that asks is told no.
    pub(super) fn close_phone_sheet(&mut self, cx: &mut Context<Self>) {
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
        let nothing = offered(owner, cx)
            .iter()
            .all(|a| sheet.left_out.contains(&a.id));
        let Stage::Code(code) = &mut sheet.stage else {
            return;
        };
        let OfferState::Asking { number, .. } = &code.state else {
            return;
        };
        let (Some(offer), false, false) = (&code.offer, nothing, code.sending) else {
            return;
        };
        let (offer, number) = (offer.clone(), number.clone());
        let make = owner.for_phone(&sheet.left_out, cx);
        code.sending = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let sent = cx
                .background_executor()
                .spawn(async move {
                    let (settings, sign_ins, went) = make()?;
                    // Not an error to show when the phone left meanwhile: the next look says so.
                    if let Err(error) = offer.give(&number, settings, &sign_ins)
                        && offer.state() == OfferState::Expired
                        && !offer.time_left().is_zero()
                    {
                        return Err(error);
                    }
                    anyhow::Ok(went)
                })
                .await;
            this.update(cx, |this, cx| {
                let Some(sheet) = this.phone.as_mut().filter(|s| s.round == round) else {
                    return;
                };
                let Stage::Code(code) = &mut sheet.stage else {
                    return;
                };
                match sent {
                    Ok(went) => code.went = went,
                    Err(error) => {
                        code.sending = false;
                        let error = format!("{error:#}");
                        sheet.note = Some(t!("settings-phone-not-sent", error = error));
                    }
                }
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
        let sheet = self.phone.as_ref()?;
        let mut stops = Vec::new();
        if sheet.asking().is_some() {
            let all = offered(self.owner.read(cx), cx);
            let ids: Vec<SharedString> = all.iter().map(|a| tick_id(&a.id)).collect();
            stops.extend(ids.into_iter().map(|id| self.stops.handle(id, cx)));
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
            Some((OfferState::Asking { device, .. }, _)) => (
                t!("settings-phone-ask", device = device),
                t!("settings-phone-ask-detail"),
            ),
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
                OfferState::Waiting => Some(waiting(t, code)),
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
        Some(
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
                .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.close_phone_sheet(cx)))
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
                                .text_size(dp(15.))
                                .line_height(dp(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(div().text_color(t.text2).child(detail))
                        .children(body)
                        .children(sheet.note.clone().map(|note| {
                            meta(note.clone(), t.error)
                                .id("phone-note")
                                .role(Role::Alert)
                                .aria_live(gpui::Live::Assertive)
                                .aria_label(note)
                        }))
                        .child(
                            crate::ui::dialog_buttons(
                                None,
                                [close.into_any_element()].into_iter().chain(action),
                            )
                            .pt(dp(10.)),
                        ),
                )
                .into_any_element(),
        )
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
            Action::Send => t!("settings-phone-send"),
            Action::NewCode(label) => label.clone(),
        };
        let all = offered(self.owner.read(cx), cx);
        let nothing = all.iter().all(|a| sheet.left_out.contains(&a.id));
        let off = matches!(action, Action::Send) && (sheet.sending() || nothing);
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
        let all = offered(self.owner.read(cx), cx);
        let sending = sheet.sending();
        let spoken = t!("settings-phone-number", number = number);
        let rows = all.into_iter().enumerate().map(|(at, asked)| {
            let on = !sheet.left_out.contains(&asked.id);
            let id = tick_id(&asked.id);
            let hint = match (asked.calendar, asked.google) {
                (false, false) => None,
                (false, true) => Some(t!("settings-phone-sign-in-there")),
                (true, false) => Some(t!("settings-phone-calendar")),
                (true, true) => Some(t!("settings-phone-calendar-sign-in-there")),
            };
            // What asks for something later stands out from what does not.
            let color = if asked.google { t.amber } else { t.text3 };
            divided(
                t,
                at > 0,
                div()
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
                                    .child(asked.name.clone()),
                            )
                            .children(hint.clone().map(|hint| meta(hint, color))),
                    )
                    .child(
                        switch(t, id.clone(), on)
                            .aria_label(asked.name)
                            .when_some(hint, |d, hint| d.aria_description(hint))
                            .aria_disabled(sending)
                            .stop(self.stops.get(id, cx).round(10.5), t)
                            .when(sending, |d| d.opacity(0.5))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.tick_phone_account(&asked.id, cx)
                            })),
                    ),
            )
        });
        let rows: Vec<AnyElement> = rows.map(IntoElement::into_any_element).collect();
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
            .child(
                div()
                    .id("phone-accounts")
                    .min_h(dp(0.))
                    .max_h(dp(220.))
                    .overflow_y_scroll()
                    .rounded(dp(10.))
                    .border_1()
                    .border_color(t.border)
                    .children(rows),
            )
            .child(meta(t!("settings-phone-ask-secrets"), t.text3).flex_none())
            .into_any_element()
    }
}

/// The code and how long it still works.
fn waiting(t: &Theme, code: &Code) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(dp(10.))
        .pt(dp(6.))
        .child(
            div()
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
                .child(code_view(code.drawn.clone())),
        )
        .child(meta(
            t!("settings-phone-time-left", time = clock(code.left)),
            t.text3,
        ))
        .into_any_element()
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
