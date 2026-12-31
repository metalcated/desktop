//! Add account › From another computer or phone: the short code Mirador shows on a computer that
//! has the accounts (Settings › Accounts › Set up a phone or computer), typed or pasted here.
//! Both computers then show the same number, and once the user says yes on the other one, its
//! accounts come over the local network with their sign-ins (`computers.rs` puts them in
//! place). A page of the Add account sheet, as the forms are: on the first run, over the main
//! window and in Settings. Accounts that are on a phone come by a code here that it scans
//! (`phone.rs`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::app::computers::TakenIn;
use futures::StreamExt as _;
use gpui::Task;
use mirador_core::phone_setup::{self, Hello, Received, RequestState, SetupError, TypedCode};

/// The page, from its card until it is left. Dropping it stops the asking.
pub(super) struct FromComputer {
    code: Entity<TextInput>,
    pub(super) stage: Stage,
    cancel: Arc<AtomicBool>,
    /// Done's button, or New code's.
    pub(super) done: FocusHandle,
    /// To the page's other way, a code to type or one for a phone to scan, and back.
    pub(super) link: FocusHandle,
    _typing: gpui::Subscription,
}

pub(super) enum Stage {
    Typing,
    /// The accounts are on a phone: a code for it, and then the number it shows.
    Scan(phone::Scan),
    /// The other computer is looked for.
    Looking,
    /// Its user is asked. This number shows there too.
    Asking(SharedString),
    /// What it gave is being put in place.
    Adding,
    /// It is in place, and something is left to do.
    Done(TakenIn),
}

impl Drop for FromComputer {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

/// What comes back from the other computer, in its own time.
pub(super) enum Heard {
    Number(String),
    Answer(Result<Received, SetupError>),
}

/// Why nothing came, in the app's words. `None` when the user gave up themselves.
fn why_not(error: SetupError) -> Option<SharedString> {
    Some(match error {
        SetupError::NotACode => t!("computer-check-code"),
        SetupError::Newer => t!("computer-newer"),
        SetupError::Interrupted => t!("computer-not-sent"),
        SetupError::Cancelled => return None,
        // macOS asks once whether an app may look for others on the network, and a no there
        // looks the same as a computer that is off.
        SetupError::NotFound if cfg!(target_os = "macos") => {
            let says = [t!("computer-not-found"), t!("computer-not-found-mac")];
            says.join(" ").into()
        }
        SetupError::NotFound => t!("computer-not-found"),
    })
}

impl AccountSheet {
    /// The page's title, while it is shown.
    pub(super) fn computer_title(&self) -> Option<SharedString> {
        Some(match self.computer.as_ref()?.stage {
            Stage::Done(_) => t!("computer-done"),
            Stage::Scan(_) => t!("computer-phone"),
            _ => t!("computer-card"),
        })
    }

    /// The page's stops over the main window: its field and the link under it, or its button.
    pub(super) fn computer_order(&self, cx: &App) -> Option<Vec<FocusHandle>> {
        let from = self.computer.as_ref()?;
        Some(match &from.stage {
            Stage::Done(_) => vec![from.done.clone()],
            Stage::Scan(scan) => {
                let again = scan.again().map(|_| from.done.clone());
                again.into_iter().chain([from.link.clone()]).collect()
            }
            _ => vec![from.code.read(cx).focus_handle(cx), from.link.clone()],
        })
    }
}

impl Mirador {
    /// The card's page, its field empty.
    pub(super) fn show_from_computer(&mut self, cx: &mut Context<Self>) {
        let t = self.theme();
        let Some(sheet) = &mut self.account_sheet else {
            return;
        };
        let in_settings = sheet.in_settings;
        let code = cx.new(|cx| {
            let mut input = TextInput::new(cx, "K7F4 9QXM 2RTB 6HWD", t.faint, t.violet);
            if in_settings {
                input.tab_moves_focus();
            } else {
                input.make_tab_stop();
            }
            input
        });
        let typing = cx.subscribe(&code, |this, input, event: &InputEvent, cx| match event {
            InputEvent::Enter => this.ask_other_computer(cx),
            InputEvent::Changed => this.computer_code_typed(cx),
            InputEvent::Tab | InputEvent::BackTab => {
                let from = input.read(cx).focus_handle(cx);
                this.account_sheet_tab(&from, matches!(event, InputEvent::BackTab), cx)
            }
            _ => {}
        });
        let focus = code.read(cx).focus_handle(cx);
        sheet.choosing = false;
        sheet.error = None;
        sheet.computer = Some(FromComputer {
            code,
            stage: Stage::Typing,
            cancel: Arc::default(),
            done: cx.focus_handle().tab_stop(true),
            link: cx.focus_handle().tab_stop(true),
            _typing: typing,
        });
        self.account_sheet_focus(focus);
        cx.notify();
    }

    /// Straight to the page (screenshots): `computer-code`, `computer-number` with the other
    /// one waiting for a yes, `computer-done` with something left to do, `computer-phone` with
    /// the code for a phone, `computer-phone-number` once one scanned it.
    pub(in crate::app) fn show_from_computer_at(&mut self, screen: &str, cx: &mut Context<Self>) {
        self.open_account_sheet(None, cx);
        self.show_from_computer(cx);
        let from = self
            .account_sheet
            .as_mut()
            .and_then(|s| s.computer.as_mut());
        let Some(from) = from else {
            return;
        };
        match screen {
            "computer-number" => from.stage = Stage::Asking("482 913".into()),
            "computer-phone" => {
                from.stage = Stage::Scan(phone::Scan::sample(RequestState::Waiting));
            }
            "computer-phone-number" => {
                from.stage = Stage::Scan(phone::Scan::sample(RequestState::Asked {
                    device: "Mira's iPhone".into(),
                    number: "482 913".into(),
                }));
            }
            "computer-done" => {
                from.stage = Stage::Done(TakenIn {
                    signed_in: vec!["mira@northwind.studio".into()],
                    signed_out: vec!["mira.kovac@gmail.com".into()],
                    missing: Vec::new(),
                })
            }
            _ => {}
        }
    }

    /// From the code to type to one for a phone to scan, or back.
    fn computer_other_way(&mut self, cx: &mut Context<Self>) {
        let from = self.account_sheet.as_ref();
        match from.and_then(|sheet| Some(&sheet.computer.as_ref()?.stage)) {
            // The field empty again, and what was asked for no longer waited for.
            Some(Stage::Scan(_)) => {
                if let Some(sheet) = &mut self.account_sheet {
                    sheet.attempt = next_attempt();
                }
                self.show_from_computer(cx)
            }
            Some(_) => self.show_code_for_phone(cx),
            None => {}
        }
    }

    /// A wrong letter is said as soon as the code is as long as one.
    fn computer_code_typed(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = &mut self.account_sheet else {
            return;
        };
        let Some(from) = sheet.computer.as_ref() else {
            return;
        };
        let wrong = phone_setup::typed_code(&from.code.read(cx).text()) == TypedCode::Wrong;
        sheet.error = wrong.then(|| t!("computer-check-code").into());
        cx.notify();
    }

    /// Connect: the other computer is looked for, and its user is asked.
    fn ask_other_computer(&mut self, cx: &mut Context<Self>) {
        // It has no place for accounts and asks nothing of the network.
        let sample = self.is_demo() && sample_asked_for();
        let hello = self.hello(cx);
        let Some(sheet) = &mut self.account_sheet else {
            return;
        };
        let Some(from) = &mut sheet.computer else {
            return;
        };
        if !matches!(from.stage, Stage::Typing) {
            return;
        }
        let code = from.code.read(cx).text();
        let wrong = match phone_setup::typed_code(&code) {
            TypedCode::Unfinished => Some(t!("computer-whole-code")),
            TypedCode::Wrong => Some(t!("computer-check-code")),
            TypedCode::Whole => sample.then(|| why_not(SetupError::NotFound)).flatten(),
        };
        if let Some(wrong) = wrong {
            sheet.error = Some(wrong.into());
            cx.notify();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        from.cancel = cancel.clone();
        from.stage = Stage::Looking;
        sheet.error = None;
        sheet.attempt = next_attempt();
        let attempt = sheet.attempt;
        cx.notify();
        let (tell, mut heard) = futures::channel::mpsc::unbounded();
        // A thread of its own: it waits for the other computer, and for its user.
        std::thread::spawn(move || {
            let hello = Hello {
                name: phone_setup::this_computer(),
                ..hello
            };
            let number = |number: &str| {
                tell.unbounded_send(Heard::Number(number.to_string())).ok();
            };
            let answer = phone_setup::receive(&code, &hello, &cancel, number);
            tell.unbounded_send(Heard::Answer(answer)).ok();
        });
        cx.spawn(async move |this, cx| {
            while let Some(heard) = heard.next().await {
                let given =
                    this.update(cx, |this, cx| this.heard_from_computer(attempt, heard, cx));
                if let Ok(Some(taken)) = given {
                    let taken = taken.await;
                    this.update(cx, |this, cx| this.computer_done(attempt, taken, cx))
                        .ok();
                }
            }
        })
        .detach();
    }

    /// The page of `attempt`, unless it was left or asks again since.
    pub(super) fn computer_sheet(&mut self, attempt: u64) -> Option<&mut AccountSheet> {
        let sheet = self.account_sheet.as_mut()?;
        (sheet.attempt == attempt && sheet.computer.is_some()).then_some(sheet)
    }

    /// The number to compare, why nothing came, or what did: that is being put in place.
    pub(super) fn heard_from_computer(
        &mut self,
        attempt: u64,
        heard: Heard,
        cx: &mut Context<Self>,
    ) -> Option<Task<TakenIn>> {
        // Given up here: what came all the same is not kept.
        self.computer_sheet(attempt)?;
        cx.notify();
        let why = match heard {
            Heard::Number(number) => {
                let from = self.computer_sheet(attempt)?.computer.as_mut()?;
                from.stage = Stage::Asking(number.into());
                return None;
            }
            Heard::Answer(Ok(received)) => match self.take_in(received, true, cx) {
                Ok(taken) => {
                    let from = self.computer_sheet(attempt)?.computer.as_mut()?;
                    from.stage = Stage::Adding;
                    return Some(taken);
                }
                Err(why) => Some(t!("computer-unreadable", error = why)),
            },
            Heard::Answer(Err(why)) => why_not(why),
        };
        let sheet = self.computer_sheet(attempt)?;
        sheet.error = why.map(Into::into);
        let from = sheet.computer.as_mut()?;
        from.stage = Stage::Typing;
        let field = from.code.read(cx).focus_handle(cx);
        self.account_sheet_focus(field);
        None
    }

    /// All of it is in place. With nothing left to do the sheet goes, and a notice says so.
    pub(super) fn computer_done(&mut self, attempt: u64, taken: TakenIn, cx: &mut Context<Self>) {
        // It is told what was kept, at once.
        self.ask_computers_now(cx);
        let left = taken.left_to_do().is_some();
        let sheet = self.computer_sheet(attempt).filter(|_| left);
        let from = sheet.and_then(|sheet| sheet.computer.as_mut());
        match from {
            Some(from) => {
                from.stage = Stage::Done(taken);
                let done = from.done.clone();
                self.account_sheet_focus(done);
            }
            None => {
                if self.computer_sheet(attempt).is_some() {
                    self.close_account_sheet(cx);
                }
                self.tell(done_words(&taken));
            }
        }
        cx.notify();
    }

    /// The page, under its title: the same wherever the sheet is.
    pub(super) fn computer_page(&self, t: &Theme, cx: &mut Context<Self>) -> Option<Div> {
        let sheet = self.account_sheet.as_ref()?;
        let from = sheet.computer.as_ref()?;
        let words = |id: &'static str, text: SharedString| {
            div()
                .id(id)
                .role(Role::Paragraph)
                .aria_label(text.clone())
                .text_size(dp(13.5))
                .line_height(dp(19.))
                .text_color(t.text2)
                .child(text)
        };
        let page = div().flex().flex_col().gap(dp(14.));
        let compared = |number: SharedString| {
            div()
                .id("computer-number")
                .debug_selector(|| "computer-number".into())
                .role(Role::Status)
                .aria_live(gpui::Live::Assertive)
                .aria_label(t!("settings-phone-number", number = number.clone()))
                .py(dp(6.))
                .text_size(dp(30.))
                .line_height(dp(38.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_center()
                .child(number)
        };
        let asked = match &from.stage {
            Stage::Scan(scan) => scan.number(),
            _ => None,
        };
        Some(match &from.stage {
            Stage::Typing | Stage::Looking => page
                .child(words("computer-how", t!("computer-how")))
                .child(self.computer_field(t, from, cx))
                .child(computer_status(t, sheet, from))
                .child(self.computer_buttons(t, sheet, from, cx))
                .child(other_way(t, from, cx)),
            Stage::Asking(number) => page
                .child(words("computer-compare", t!("computer-compare")))
                .child(compared(number.clone()))
                .child(self.computer_buttons(t, sheet, from, cx)),
            Stage::Scan(scan) => match asked {
                Some(number) => page
                    .child(words("computer-compare", t!("computer-phone-compare")))
                    .child(compared(number))
                    .child(self.computer_buttons(t, sheet, from, cx)),
                None => page
                    .child(words("computer-how", t!("computer-phone-how")))
                    .children(self.scan_page(t, sheet, scan, cx))
                    .child(self.computer_buttons(t, sheet, from, cx))
                    .child(other_way(t, from, cx)),
            },
            Stage::Adding => page.child(words("computer-adding", t!("computer-adding"))),
            Stage::Done(taken) => {
                let done = button(
                    t,
                    ButtonKind::Primary,
                    &t!("settings-phone-done"),
                    Some("↵"),
                )
                .id("computer-done")
                .debug_selector(|| "computer-done".into())
                .a11y_button(t!("settings-phone-done"))
                .press_soft();
                let done = keyed(
                    done,
                    &from.done,
                    |this, cx| this.close_account_sheet(cx),
                    cx,
                );
                page.child(words("computer-taken", done_words(taken)))
                    .child(crate::ui::dialog_buttons(None, [done.into_any_element()]))
            }
        })
    }

    fn computer_field(&self, t: &Theme, from: &FromComputer, cx: &mut Context<Self>) -> Div {
        let looking = matches!(from.stage, Stage::Looking);
        from.code
            .update(cx, |input, _| input.set_label(t!("computer-code")));
        div()
            .flex()
            .flex_col()
            .gap(dp(6.))
            .child(meta(t!("computer-code"), t.text3))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(dp(46.))
                    .px(dp(14.))
                    .rounded(dp(10.))
                    .bg(t.hover)
                    .border_1()
                    .border_color(t.border)
                    .text_size(dp(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .when(looking, |d| d.opacity(0.6))
                    .child(div().w_full().child(from.code.clone())),
            )
    }

    /// Back to the cards, and Connect while there is something to connect to.
    fn computer_buttons(
        &self,
        t: &Theme,
        sheet: &AccountSheet,
        from: &FromComputer,
        cx: &mut Context<Self>,
    ) -> Div {
        // In Settings, the page's back link goes back instead.
        let back = (!sheet.in_settings).then(|| {
            button(t, ButtonKind::Secondary, &t!("accounts-back"), None)
                .id("account-back")
                .a11y_button(t!("accounts-back"))
                .press_soft()
                .on_click(cx.listener(|this, _, _, cx| this.back_to_account_choices(cx)))
                .into_any_element()
        });
        let connect = |label: SharedString| {
            button(t, ButtonKind::Primary, &label, Some("↵"))
                .id("computer-connect")
                .debug_selector(|| "computer-connect".into())
                .a11y_button(label)
                .aria_keyshortcuts(crate::shortcuts::shown("↵"))
        };
        let connect = match from.stage {
            Stage::Typing => Some(
                connect(t!("computer-connect"))
                    .when(sheet.in_settings, |d| {
                        d.track_focus(&sheet.buttons[2])
                            .relative()
                            .child(super::super::settings_keys::ring(&sheet.buttons[2], 9., t))
                    })
                    .press_soft()
                    .on_click(cx.listener(|this, _, _, cx| this.ask_other_computer(cx)))
                    .into_any_element(),
            ),
            Stage::Looking => Some(
                connect(t!("computer-connect"))
                    .aria_disabled(true)
                    .opacity(0.5)
                    .cursor_default()
                    .into_any_element(),
            ),
            _ => None,
        };
        crate::ui::dialog_buttons(back, connect)
    }
}

/// What went wrong, where something did.
pub(super) fn error_of(t: &Theme, sheet: &AccountSheet) -> Option<AnyElement> {
    let error = sheet.error.as_ref()?;
    let shown = div()
        .id("account-error")
        .role(Role::Alert)
        .aria_live(gpui::Live::Assertive)
        .aria_label(error.text.clone())
        .child(error_callout(t, &error.text, None));
    Some(shown.into_any_element())
}

/// Over a hairline, to a code for a phone to scan, or back to the field for a typed one.
fn other_way(t: &Theme, from: &FromComputer, cx: &mut Context<Mirador>) -> Div {
    let (before, link) = match from.stage {
        Stage::Scan(_) => (t!("computer-on-computer"), t!("computer-type-code")),
        _ => (t!("computer-on-phone"), t!("computer-scan-code")),
    };
    let bright = t.text;
    let link = div()
        .id("computer-other-way")
        .debug_selector(|| "computer-other-way".into())
        .a11y_button(link.clone())
        .aria_description(before.clone())
        .map(|d| {
            footer_link(
                d,
                &from.link,
                bright,
                |this, cx| this.computer_other_way(cx),
                cx,
            )
        })
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.violet)
        .hover(move |s| s.text_color(bright).underline())
        .child(link);
    div()
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(dp(4.))
        .pt(dp(14.))
        .border_t_1()
        .border_color(t.border)
        .text_size(dp(12.5))
        .text_color(t.text3)
        .child(before)
        .child(link)
}

/// What went wrong, that the other computer is looked for, or that the sign-ins come too.
fn computer_status(t: &Theme, sheet: &AccountSheet, from: &FromComputer) -> AnyElement {
    if let Some(error) = error_of(t, sheet) {
        return error;
    }
    let status = match from.stage {
        Stage::Looking => t!("computer-looking"),
        _ => t!("computer-private"),
    };
    meta(status.clone(), t.text3)
        .id("account-status")
        .role(Role::Status)
        .aria_live(gpui::Live::Polite)
        .aria_label(status)
        .into_any_element()
}

/// What came, and what is left to do.
fn done_words(taken: &TakenIn) -> SharedString {
    let here = match &taken.signed_in[..] {
        [] => None,
        accounts => {
            let accounts = settings_window::listed(accounts);
            Some(t!("computer-signed-in", accounts = accounts))
        }
    };
    let left = taken.left_to_do();
    let says: Vec<SharedString> = here.into_iter().chain(left).collect();
    match says.is_empty() {
        true => t!("computer-nothing-new"),
        false => says.join(" ").into(),
    }
}

#[cfg(test)]
impl Mirador {
    pub(in crate::app) fn computer_number(&self) -> Option<String> {
        let from = self.account_sheet.as_ref()?.computer.as_ref()?;
        match &from.stage {
            Stage::Asking(number) => Some(number.to_string()),
            Stage::Scan(scan) => scan.number().map(|number| number.to_string()),
            _ => None,
        }
    }

    /// The code a phone would scan.
    pub(in crate::app) fn code_for_phone(&self) -> Option<String> {
        let from = self.account_sheet.as_ref()?.computer.as_ref()?;
        match &from.stage {
            Stage::Scan(scan) => scan.text(),
            _ => None,
        }
    }

    pub(in crate::app) fn computer_error(&self) -> Option<SharedString> {
        let sheet = self.account_sheet.as_ref()?;
        sheet.computer.as_ref()?;
        Some(sheet.error.as_ref()?.text.clone())
    }

    /// Once something is left to do: what came.
    pub(in crate::app) fn computer_taken(&self) -> Option<TakenIn> {
        let from = self.account_sheet.as_ref()?.computer.as_ref()?;
        match &from.stage {
            Stage::Done(taken) => Some(taken.clone()),
            _ => None,
        }
    }
}
