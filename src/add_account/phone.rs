//! Add account › From another computer or phone, for accounts that are on a phone: a QR code
//! here that Mirador on the phone scans. Both then show the same number, and once the user
//! says yes on the phone, its accounts come over the local network with their sign-ins, and are
//! put in place as another computer's are. The other way round from Settings › Accounts › Set
//! up a phone or computer (`settings_phone.rs`), and no pairing: what is added on either later
//! stays there.
//!
//! This computer listens only while the page is up, and shows nothing of a connection that did
//! not prove it has the code.

use std::rc::Rc;

use super::super::setup_code::{Drawn, blank_code, clock, shown_code};
use super::computer::Stage;
use super::*;
use anyhow::Context as _;
use mirador_core::phone_setup::{self, Hello, Request, RequestState};

/// How often the page looks at what the phone does.
const LOOK: Duration = Duration::from_millis(200);

/// The code a phone scans, from when it is asked for until its page is left. Dropping it ends
/// the code, and a phone that asks its user is told.
pub(super) enum Scan {
    Making,
    /// This computer is on no network a phone could reach it on.
    Failed,
    Code(Shown),
}

pub(super) struct Shown {
    /// `None` on the sample data, which takes nothing.
    request: Option<Arc<Request>>,
    drawn: Rc<Drawn>,
    /// The request's state and its seconds left, as last looked at.
    state: RequestState,
    left: u64,
}

impl Scan {
    /// The number a phone shows, while its user is asked.
    pub(super) fn number(&self) -> Option<SharedString> {
        match self {
            Scan::Code(Shown {
                state: RequestState::Asked { number, .. },
                ..
            }) => Some(number.clone().into()),
            _ => None,
        }
    }

    /// What the page's button does: `None` while the code works, or a phone asks.
    pub(super) fn again(&self) -> Option<SharedString> {
        match self {
            Scan::Failed => Some(t!("settings-phone-try-again")),
            Scan::Code(shown) if shown.state == RequestState::Expired => {
                Some(t!("settings-phone-new-code"))
            }
            _ => None,
        }
    }

    /// The sample data's page: a code that goes nowhere, in this state.
    pub(super) fn sample(state: RequestState) -> Scan {
        let drawn = Drawn::of("Mirador's sample data takes no accounts from a phone.");
        drawn.map_or(Scan::Failed, |drawn| {
            Scan::Code(Shown {
                request: None,
                drawn: Rc::new(drawn),
                state,
                left: phone_setup::LIFETIME.as_secs(),
            })
        })
    }

    #[cfg(test)]
    pub(super) fn text(&self) -> Option<String> {
        match self {
            Scan::Code(shown) => Some(shown.request.as_ref()?.code().to_string()),
            _ => None,
        }
    }
}

impl Mirador {
    /// A code for the phone to scan, in place of the field for a typed one, or of the code
    /// before, which ends.
    pub(super) fn show_code_for_phone(&mut self, cx: &mut Context<Self>) {
        // It has no place for accounts, and listens to nothing.
        let sample = self.is_demo() && sample_asked_for();
        let hello = self.hello(cx);
        let Some(sheet) = &mut self.account_sheet else {
            return;
        };
        let Some(from) = &mut sheet.computer else {
            return;
        };
        // Whatever was asked for before is no longer waited for.
        sheet.attempt = next_attempt();
        sheet.error = None;
        let attempt = sheet.attempt;
        let focus = from.link.clone();
        from.stage = Stage::Scan(match sample {
            true => Scan::sample(RequestState::Waiting),
            false => Scan::Making,
        });
        self.account_sheet_focus(focus);
        cx.notify();
        if sample {
            return;
        }
        cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async move {
                let request = Request::open(&Hello {
                    name: phone_setup::this_computer(),
                    ..hello
                })?;
                let drawn = Drawn::of(request.code());
                anyhow::Ok((request, drawn.context("the code is too long to draw")?))
            });
            let made = made.await;
            let shown = this.update(cx, |this, cx| {
                let Some(scan) = this.scan_of(attempt) else {
                    return false;
                };
                cx.notify();
                match made {
                    Ok((request, drawn)) => {
                        *scan = Scan::Code(Shown {
                            state: request.state(),
                            left: request.time_left().as_secs(),
                            request: Some(Arc::new(request)),
                            drawn: Rc::new(drawn),
                        });
                        true
                    }
                    Err(error) => {
                        eprintln!("mirador: no code for a phone: {error:#}");
                        *scan = Scan::Failed;
                        false
                    }
                }
            });
            if !matches!(shown, Ok(true)) {
                return;
            }
            loop {
                cx.background_executor().timer(LOOK).await;
                match this.update(cx, |this, cx| this.look_at_giver(attempt, cx)) {
                    Ok(Looked::Waits) => {}
                    Ok(Looked::Came(received)) => {
                        let taken = this.update(cx, |this, cx| {
                            let what = computer::Heard::Answer(Ok(received));
                            this.heard_from_computer(attempt, what, cx)
                        });
                        if let Ok(Some(taken)) = taken {
                            let taken = taken.await;
                            this.update(cx, |this, cx| this.computer_done(attempt, taken, cx))
                                .ok();
                        }
                        return;
                    }
                    Ok(Looked::Over) | Err(_) => return,
                }
            }
        })
        .detach();
    }

    /// The code of `attempt`, unless its page was left or shows another since.
    fn scan_of(&mut self, attempt: u64) -> Option<&mut Scan> {
        match &mut self.computer_sheet(attempt)?.computer.as_mut()?.stage {
            Stage::Scan(scan) => Some(scan),
            _ => None,
        }
    }

    /// Takes in what the phone did since.
    fn look_at_giver(&mut self, attempt: u64, cx: &mut Context<Self>) -> Looked {
        let Some(Scan::Code(shown)) = self.scan_of(attempt) else {
            return Looked::Over;
        };
        let Some(request) = shown.request.clone() else {
            return Looked::Over;
        };
        let (state, left) = (request.state(), request.time_left().as_secs());
        if state == shown.state && left == shown.left {
            return Looked::Waits;
        }
        cx.notify();
        let before = std::mem::replace(&mut shown.state, state);
        shown.left = left;
        let now = shown.state.clone();
        if let (RequestState::Asked { device, .. }, RequestState::Waiting) = (&before, &now) {
            // It left, or its user said no. The code still works.
            let says = t!("computer-phone-left", device = device);
            if let Some(sheet) = self.computer_sheet(attempt) {
                sheet.error = Some(says.into());
            }
        } else if before != now
            && let Some(sheet) = self.computer_sheet(attempt)
        {
            sheet.error = None;
        }
        match now {
            RequestState::Given { .. } => request.take().map_or(Looked::Over, Looked::Came),
            RequestState::Expired => Looked::Over,
            _ => Looked::Waits,
        }
    }

    /// The code, the number once a phone scanned it, or why there is none.
    pub(super) fn scan_page(
        &self,
        t: &Theme,
        sheet: &AccountSheet,
        scan: &Scan,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let blank = |says: SharedString| vec![blank_code(t, says)];
        let mut page = match scan {
            Scan::Making => blank(t!("settings-phone-making")),
            Scan::Failed => blank(t!("computer-phone-failed")),
            Scan::Code(shown) => match &shown.state {
                RequestState::Waiting => {
                    let time = t!("settings-phone-time-left", time = clock(shown.left));
                    let code = shown_code(t, t!("computer-phone-code"), shown.drawn.clone());
                    let code = div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(dp(12.))
                        .child(code)
                        .child(meta(time, t.text3));
                    vec![code.into_any_element()]
                }
                RequestState::Expired => blank(t!("settings-phone-expired")),
                // The number is the whole page (`computer_page`), and what came goes in place.
                RequestState::Asked { .. } | RequestState::Given { .. } => Vec::new(),
            },
        };
        page.extend(computer::error_of(t, sheet));
        let again = scan.again().map(|label| {
            let again = button(t, ButtonKind::Primary, &label, Some("↵"))
                .id("computer-again")
                .debug_selector(|| "computer-again".into())
                .a11y_button(label)
                .press_soft();
            let focus = sheet.computer.as_ref().map(|from| from.done.clone());
            let focus = focus.unwrap_or_else(|| cx.focus_handle());
            keyed(again, &focus, |this, cx| this.show_code_for_phone(cx), cx).into_any_element()
        });
        page.extend(again);
        page
    }
}

/// What a look at the phone found.
enum Looked {
    Waits,
    Came(phone_setup::Received),
    Over,
}
