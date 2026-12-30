//! Setting this computer up from another one that has Mirador (`mirador_core::phone_setup`, the
//! side a phone is on): what the other one gives is put in place here, the accounts with their
//! sign-ins, the calendars, and on a computer without accounts the settings too. The dialog
//! that asks for the code is Add account's (`add_account/computer.rs`).
//!
//! From then on the two are paired, as a phone is: an account added there later comes here
//! once its user there said it should. This computer asks for it while Mirador runs. It goes
//! one way: what is added here stays here.

use std::sync::atomic::AtomicBool;
use std::sync::mpsc;

use super::*;
use futures::StreamExt as _;
use gpui::Task;
use mirador_core::backup::Backup;
use mirador_core::phone_setup::{self, Hello, PairedComputer, Received};

/// How often the computers this one was set up from are asked for new accounts.
const EVERY: Duration = Duration::from_secs(60);
/// How long putting them in place can take, while the other computer waits to hear what was
/// kept: less than it waits.
const PUT_AWAY: Duration = Duration::from_secs(50);

/// The asking, for as long as the app runs.
#[derive(Default)]
pub(super) struct Computers {
    /// They are being asked now.
    asking: bool,
    asked: Option<std::time::Instant>,
}

/// What another computer gave, once it is in place: the accounts by address, and the
/// calendars by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct TakenIn {
    /// Signed in to, and here.
    pub(super) signed_in: Vec<String>,
    /// Here, but they need signing in to again.
    pub(super) signed_out: Vec<String>,
    /// Not here, as this copy of Mirador has no way to sign in to them.
    pub(super) missing: Vec<String>,
}

/// What a paired computer gave, and where to say what is here then.
struct Given {
    computer: PairedComputer,
    received: Received,
    kept: mpsc::Sender<Hello>,
}

impl Mirador {
    /// What this computer has, for the other one: by marks that say nothing to one that does
    /// not have the same. Without its name, which takes a look at the system
    /// (`phone_setup::this_computer`).
    pub(super) fn hello(&self, cx: &App) -> Hello {
        let desk = self.calendar.desk.read(cx);
        let accounts = self.settings.accounts.iter();
        let mail = accounts.map(|account| phone_setup::mail_mark(&account.email));
        let calendars = desk.offered_to_phone().into_iter().map(|c| c.mark);
        let pairings = self.settings.paired_computers.iter();
        Hello {
            has: mail.chain(calendars).collect(),
            pairings: pairings.map(|computer| computer.id.clone()).collect(),
            google: desk.provider(crate::calendar::Provider::Google),
            computer: true,
            ..Hello::default()
        }
    }

    /// Puts what another computer gave in place. Set up `anew`, a computer without accounts
    /// gets all of it, the settings too; one that is in use gets the accounts it does not
    /// have, and nothing else changes. The error is what to say when it can't be read.
    pub(super) fn take_in(
        &mut self,
        received: Received,
        anew: bool,
        cx: &mut Context<Self>,
    ) -> Result<Task<TakenIn>, SharedString> {
        let mut backup = Backup::read(&received.settings).map_err(|why| why.to_string())?;
        backup.with_ways_in(self.config.is_some(), self.microsoft.is_some());
        let anew = anew && self.settings.accounts.is_empty();
        if !anew {
            settings_window::new_alone(&mut backup, &self.settings);
        }
        let plan = backup.plan(&self.settings);
        self.import_backup(&backup, cx);
        // The accounts as they are now: those added have their ids.
        let settings = self.settings.clone();
        let microsoft = self.microsoft.clone();
        let add_filters = self.add_filters_of(backup);
        let mut given = received.sign_ins;
        let pairing = given.pairing.take();
        let accounts = std::mem::take(&mut given.accounts);
        let kept = cx.background_executor().spawn(async move {
            // Before the sign-ins: an account's mail opens once it has one.
            add_filters();
            let signed_in = phone_setup::keep_sign_ins(&settings, &accounts, microsoft.as_ref());
            let computer = pairing.and_then(|pairing| {
                // Its accounts are here all the same; the next code pairs it.
                phone_setup::keep_pairing(&pairing)
                    .inspect_err(|why| {
                        eprintln!("mirador: the pairing with the computer was not kept: {why:#}")
                    })
                    .ok()?;
                Some(PairedComputer::of(&pairing))
            });
            (signed_in, computer)
        });
        Ok(cx.spawn(async move |this, cx| {
            let (signed_in, computer) = kept.await;
            let taken = this.update(cx, |this, cx| {
                this.connect_signed_in(&signed_in, anew, cx);
                let accounts = this.settings.accounts.clone();
                let desk = this.calendar.desk.clone();
                let calendars = desk.update(cx, |desk, cx| {
                    desk.keep_from_computer(&accounts, &given.calendars, given.looks, cx)
                });
                this.calendars_with_mail(None, cx);
                if let Some(computer) = computer {
                    let computers = &mut this.settings.paired_computers;
                    // Where it is may be new for one that is kept already.
                    match computers.iter_mut().find(|c| c.id == computer.id) {
                        Some(kept) => *kept = computer,
                        None => computers.push(computer),
                    }
                }
                this.save_settings(cx);
                cx.notify();
                let is_in = |email: &String| {
                    let mut accounts = accounts.iter().filter(|a| signed_in.contains(&a.id));
                    accounts.any(|a| a.email.trim().eq_ignore_ascii_case(email.trim()))
                };
                let (signed_in, mut signed_out): (Vec<String>, Vec<String>) =
                    plan.added.into_iter().partition(is_in);
                signed_out.extend(calendars);
                TakenIn {
                    signed_in,
                    signed_out,
                    missing: plan.missing,
                }
            });
            taken.unwrap_or_default()
        }))
    }

    /// The accounts `ids` have a sign-in from now on: they connect. On a computer set up
    /// `anew` one of them is shown, and one shown signed out makes way for them too.
    fn connect_signed_in(&mut self, ids: &[String], anew: bool, cx: &mut Context<Self>) {
        let Some(first) = ids.first() else {
            return;
        };
        for id in ids {
            self.others.remove(id);
        }
        let shown = ids.contains(&self.account_id);
        if self.connection.is_none() && (anew || shown || self.status == Status::SignedOut) {
            let id = if shown {
                self.account_id.clone()
            } else {
                first.clone()
            };
            self.start_first_sync(&id, cx);
            self.reset_account(id, cx);
            self.connect(false, cx);
        }
        self.connect_others(cx);
    }

    /// Asks the paired computers every so often, for as long as the app runs.
    pub(super) fn watch_computers(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(EVERY).await;
                if this.update(cx, |this, cx| this.ask_computers(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Asks the computers this one was set up from for the accounts their users picked for it
    /// since, if it was a while ago: also when Mirador comes to the front. Nothing is said when
    /// none has any, or is on this network: that is the usual answer.
    pub(super) fn ask_computers(&mut self, cx: &mut Context<Self>) {
        let soon = self.computers.asked.is_some_and(|at| at.elapsed() < EVERY);
        if !soon {
            self.ask_computers_now(cx);
        }
    }

    pub(super) fn ask_computers_now(&mut self, cx: &mut Context<Self>) {
        let computers = self.settings.paired_computers.clone();
        // Before the calendars were read, theirs would seem to be missing.
        let ready = !self.is_demo() && self.calendar.desk.read(cx).ready();
        if computers.is_empty() || self.computers.asking || !ready {
            return;
        }
        self.computers.asking = true;
        self.computers.asked = Some(std::time::Instant::now());
        let hello = self.hello(cx);
        let (app, mut given) = futures::channel::mpsc::unbounded();
        // A thread of its own: it waits on the network, and on what the app does with it.
        std::thread::spawn(move || {
            let mut hello = Hello {
                name: phone_setup::this_computer(),
                ..hello
            };
            let goes_on = AtomicBool::new(false);
            for computer in computers {
                let mut now = None;
                // Whatever the reason it gives nothing, it is asked again the next time.
                let _ = phone_setup::collect(&computer, &hello, &goes_on, |received| {
                    let (kept, answer) = mpsc::channel();
                    let given = Given {
                        computer: computer.clone(),
                        received,
                        kept,
                    };
                    let kept = app.unbounded_send(given).ok();
                    let kept = kept.and_then(|()| answer.recv_timeout(PUT_AWAY).ok());
                    let kept = Hello {
                        name: hello.name.clone(),
                        ..kept.unwrap_or_else(|| hello.clone())
                    };
                    now = Some(kept.clone());
                    kept
                });
                // What one gave is here for the next.
                hello = now.unwrap_or(hello);
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some(given) = given.next().await {
                let Given {
                    computer,
                    received,
                    kept,
                } = given;
                let Ok(taken) = this.update(cx, |this, cx| this.take_in(received, false, cx))
                else {
                    return;
                };
                let taken = match taken {
                    Ok(taken) => taken.await,
                    Err(why) => {
                        eprintln!("mirador: what a computer gave could not be read: {why}");
                        TakenIn::default()
                    }
                };
                let told = this.update(cx, |this, cx| {
                    kept.send(this.hello(cx)).ok();
                    if let Some(says) = came(&computer, &taken) {
                        this.tell(says);
                    }
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
            this.update(cx, |this, _| this.computers.asking = false)
                .ok();
        })
        .detach();
    }

    /// Ends the pairing with a computer: it is not asked again. What came from it stays.
    pub(super) fn forget_computer(&mut self, id: &str, cx: &mut Context<Self>) {
        self.settings.paired_computers.retain(|c| c.id != id);
        self.save_settings(cx);
        let id = id.to_string();
        cx.background_executor()
            .spawn(async move { phone_setup::forget_pairing(&id) })
            .detach();
        cx.notify();
    }

    /// The computers this one was set up from.
    pub(super) fn paired_computers(&self) -> Vec<PairedComputer> {
        match self.is_demo() {
            true => vec![PairedComputer {
                id: "sample".into(),
                name: "MacBook Pro".into(),
                hosts: Vec::new(),
                port: 0,
            }],
            false => self.settings.paired_computers.clone(),
        }
    }
}

/// A computer's name, or what to call one whose system gave none.
pub(super) fn computer_name(computer: &PairedComputer) -> SharedString {
    match computer.name.trim() {
        "" => t!("computer-unnamed"),
        name => name.to_string().into(),
    }
}

/// What to say of accounts that came from `computer` by themselves.
fn came(computer: &PairedComputer, taken: &TakenIn) -> Option<SharedString> {
    let here: Vec<String> = [&taken.signed_in[..], &taken.signed_out[..]].concat();
    let mut says = Vec::new();
    if !here.is_empty() {
        let accounts = settings_window::listed(&here);
        let device = computer_name(computer);
        says.push(t!("computer-came", device = device, accounts = accounts));
    }
    says.extend(taken.left_to_do());
    (!says.is_empty()).then(|| says.join(" ").into())
}

impl TakenIn {
    /// What its user has to do still, or to do without. `None` when all of it is signed in.
    pub(super) fn left_to_do(&self) -> Option<SharedString> {
        let mut says = Vec::new();
        if !self.signed_out.is_empty() {
            let accounts = settings_window::listed(&self.signed_out);
            says.push(t!("computer-sign-in-again", accounts = accounts));
        }
        if !self.missing.is_empty() {
            let accounts = settings_window::listed(&self.missing);
            says.push(t!("computer-missing", accounts = accounts));
        }
        (!says.is_empty()).then(|| says.join(" ").into())
    }
}
