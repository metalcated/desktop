//! Settings › Appearance › Focused Inbox, the one place for it: the switch that divides
//! every inbox into Focused and Other, and each account's own under it. Once one is divided:
//! how strict Focused is, which kinds of mail go to Other, and the senders always shown in
//! one of the two (`focus`). Every change sorts the mail kept here again at once.

use super::*;
use mirador_core::sorting::{Kind, Strength};

/// The strengths, in the order offered.
const STRENGTHS: [Strength; 3] = [Strength::Relaxed, Strength::Balanced, Strength::Strict];

/// What a strength does, under its choice.
fn does(strength: Strength) -> SharedString {
    match strength {
        Strength::Relaxed => t!("settings-focus-relaxed-does"),
        Strength::Balanced => t!("settings-focus-balanced-does"),
        Strength::Strict => t!("settings-focus-strict-does"),
    }
}

/// Where the settings search goes for what is only there once an inbox is divided: to it,
/// or else to the switch that divides them.
fn or_switch(n: &Mirador, id: &'static str) -> gpui::ElementId {
    if n.sorts_an_inbox() {
        id.into()
    } else {
        "focused-inbox".into()
    }
}

/// The switch that divides every inbox.
fn focused_setting() -> &'static SettingMeta {
    setting!(
        Appearance,
        "focused-inbox",
        "settings-focused-inbox",
        "settings-focused-inbox-detail",
        keywords = [
            "focused inbox",
            "important",
            "newsletters",
            "promotions",
            "outlook",
            "categories",
            "split"
        ]
    )
}

/// A kind's switch.
fn kind_setting(kind: Kind) -> &'static SettingMeta {
    match kind {
        Kind::Newsletters => setting!(
            Appearance,
            "other-newsletters",
            "settings-other-newsletters",
            "settings-other-newsletters-detail",
            keywords = ["focused", "other", "digest", "subscriptions"],
            target_id = |n| or_switch(n, "other-newsletters")
        ),
        Kind::Promotions => setting!(
            Appearance,
            "other-promotions",
            "settings-other-promotions",
            "settings-other-promotions-detail",
            keywords = ["focused", "other", "offers", "marketing", "ads"],
            target_id = |n| or_switch(n, "other-promotions")
        ),
        Kind::Lists => setting!(
            Appearance,
            "other-lists",
            "settings-other-lists",
            "settings-other-lists-detail",
            keywords = ["focused", "other", "groups", "forums", "github"],
            target_id = |n| or_switch(n, "other-lists")
        ),
        Kind::Receipts => setting!(
            Appearance,
            "other-receipts",
            "settings-other-receipts",
            "settings-other-receipts-detail",
            keywords = ["focused", "other", "invoices", "deliveries", "shipping"],
            target_id = |n| or_switch(n, "other-receipts")
        ),
    }
}

/// A sender in the list: the account it was chosen for, and what their mail does there.
struct Sender {
    account: String,
    /// The account as listed, with more than one divided.
    of: Option<String>,
    address: String,
    name: String,
    other: bool,
}

impl SettingsWindow {
    /// The switch for every account and, once an inbox is divided, each account's own (with
    /// several) and how strict Focused is.
    fn focus_switches(&mut self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let n = self.owner.read(cx);
        let on = n.settings.focused_anywhere();
        let mut accounts: Vec<(String, String, String, bool)> = Vec::new();
        if on && n.settings.on_accounts().nth(1).is_some() {
            accounts.extend(n.settings.on_accounts().map(|a| {
                let divided = n.settings.categories(a) == CategoryStyle::ImportantOther;
                (
                    a.id.clone(),
                    a.shown_name().to_owned(),
                    a.email.clone(),
                    divided,
                )
            }));
        }
        let every = self.setting_row(t, focused_setting(), |id| {
            switch(t, id, on)
                .stop(self.stops.get(id, cx).round(10.5), t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.owner.update(cx, |n, cx| n.set_focused_inbox(!on, cx));
                    cx.notify();
                }))
        });
        let mut rows = vec![every];
        for (i, (id, name, email, on)) in accounts.into_iter().enumerate() {
            let detail = if name == email { "" } else { &email };
            let key = ("focused-account", i);
            let control = switch(t, key, on)
                .spoken(name.clone(), detail)
                .debug_selector(move || format!("focused-account-{i}"))
                .stop(self.stops.get(key, cx).round(10.5), t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.owner
                        .update(cx, |n, cx| n.set_account_focused(&id, !on, cx));
                    cx.notify();
                }));
            // Under the switch they belong to.
            rows.push(
                div()
                    .pl(dp(16.))
                    .child(row(t, &name, detail, control))
                    .into_any_element(),
            );
        }
        rows.extend(self.focus_strength(t, cx));
        group(t, Some(&t!("settings-focused-group")), rows)
    }

    /// How strict Focused is: a row under the switches, once an inbox is divided.
    fn focus_strength(&mut self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let setting = setting!(
            Appearance,
            "focus-strength",
            "settings-focus-strength",
            "settings-focus-strength-detail",
            keywords = [
                "focused",
                "other",
                "relaxed",
                "balanced",
                "strict",
                "aggressive"
            ],
            target_id = |n| or_switch(n, "focus-strength")
        );
        let n = self.owner.read(cx);
        if !n.sorts_an_inbox() {
            return None;
        }
        let now = n.settings.inbox_sorting.strength();
        let options = [
            t!("settings-focus-relaxed"),
            t!("settings-focus-balanced"),
            t!("settings-focus-strict"),
        ];
        let options: Vec<&str> = options.iter().map(|o| o.as_ref()).collect();
        let label = setting.label();
        let choice = self.choice_with(
            t,
            setting.id,
            &label,
            &options,
            STRENGTHS.iter().position(|s| *s == now).unwrap_or(1),
            cx,
            |this, i, cx| {
                this.owner.update(cx, |n, cx| {
                    n.change_sorting(|rules| rules.set_strength(STRENGTHS[i]), cx)
                });
                cx.notify();
            },
        );
        Some(row(t, &label, &does(now), choice))
    }

    /// An account's page, for one divided so: what its inbox is, and the way to where that is
    /// set.
    pub(super) fn focused_link(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let says = t!("settings-inbox-categories-change");
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(12.))
            .child(meta(
                t!("settings-inbox-categories-important-other"),
                t.text2,
            ))
            .child(
                button(t, ButtonKind::Secondary, &says, None)
                    .id("inbox-categories")
                    .debug_selector(|| "inbox-categories".into())
                    .a11y_button(says.clone())
                    .aria_description(t!("settings-inbox-categories-important-other"))
                    .stop(self.stops.get("inbox-categories", cx), t)
                    .press_soft()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choose_result(focused_setting(), false, cx);
                    })),
            )
            .into_any_element()
    }

    /// Under the Inbox Type: the switches, the kinds of mail that go to Other, and the
    /// senders always shown in one tab. Only the switch until an inbox is divided.
    pub(super) fn focus_groups(&mut self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // Declared for the search whether or not they show: it goes to the switch then.
        let switches = Kind::ALL.map(|kind| (kind, kind_setting(kind)));
        let senders = setting!(
            Appearance,
            "focus-senders",
            "settings-focus-senders",
            "settings-focus-senders-detail",
            keywords = ["focused", "other", "always show in", "never", "undo"],
            target_id = |n| or_switch(n, "focus-senders")
        );
        let mut out = vec![self.focus_switches(t, cx)];
        let n = self.owner.read(cx);
        if n.sorts_an_inbox() {
            let rules = n.settings.inbox_sorting;
            let gmail = n.divides_gmail();
            let rows = switches
                .into_iter()
                .map(|(kind, setting)| {
                    let on = rules.takes(kind);
                    self.setting_row(t, setting, |id| {
                        switch(t, id, on)
                            .stop(self.stops.get(id, cx).round(10.5), t)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.owner.update(cx, |n, cx| {
                                    n.change_sorting(|rules| rules.set(kind, !on), cx)
                                });
                                cx.notify();
                            }))
                    })
                })
                .collect();
            out.push(group(t, Some(&t!("settings-goes-to-other")), rows));
            if gmail {
                let says = t!("settings-focus-gmail");
                out.push(images_note("focus-gmail-note", says.to_string(), t));
            }
        }
        if self.owner.read(cx).focused_accounts().next().is_some() {
            let chosen = self.owner.read(cx).senders_in_tabs();
            let says = (!chosen.is_empty()).then(|| senders.detail().to_string());
            let rows = self.focus_senders(t, chosen, cx);
            out.push(self.setting_group(t, senders, group(t, None, rows), cx));
            out.extend(says.map(|says| images_note("focus-senders-note", says, t)));
        }
        out
    }

    /// The senders always shown in one tab, each account's: those in Focused first.
    fn focus_senders(
        &self,
        t: &Theme,
        senders: Vec<Sender>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if senders.is_empty() {
            return vec![note_row(
                t,
                &t!("settings-focus-senders-none"),
                &t!("settings-focus-senders-how"),
            )];
        }
        senders
            .into_iter()
            .enumerate()
            .map(|(i, sender)| self.focus_sender_row(t, i, sender, cx))
            .collect()
    }

    fn focus_sender_row(
        &self,
        t: &Theme,
        i: usize,
        sender: Sender,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Sender {
            account,
            of,
            address,
            name,
            other,
        } = sender;
        let title = if name.is_empty() { &address } else { &name };
        let place = match other {
            true => t!("settings-focus-senders-in-other"),
            false => t!("settings-focus-senders-in-focused"),
        };
        let detail = std::iter::once(place.to_string())
            .chain((!name.is_empty()).then(|| address.clone()))
            .chain(of)
            .collect::<Vec<_>>()
            .join(" · ");
        let (says, tab) = match other {
            true => (t!("settings-focus-senders-to-focused"), View::Priority),
            false => (t!("settings-focus-senders-to-other"), View::Other),
        };
        let mut act = |id: &'static str, says: SharedString, to: Option<View>| {
            let (account, chosen) = (account.clone(), address.clone());
            button(t, ButtonKind::Secondary, &says, None)
                .id((id, i))
                .debug_selector(move || format!("{id}-{i}"))
                .a11y_button(says.clone())
                .aria_description(address.clone())
                .stop(self.stops.get((id, i), cx), t)
                .press_soft()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let (account, chosen) = (account.clone(), chosen.clone());
                    this.owner
                        .update(cx, |n, cx| n.choose_sender(account, chosen, to, cx));
                }))
        };
        row(
            t,
            title,
            &detail,
            div()
                .flex()
                .flex_none()
                .gap(dp(8.))
                .child(act("move-focus-sender", says, Some(tab)))
                .child(act(
                    "forget-focus-sender",
                    t!("settings-focus-senders-remove"),
                    None,
                )),
        )
    }
}

impl Mirador {
    /// Whether an inbox is divided into Focused and Other by the rules set here
    /// (`Settings::inbox_sorting`): Gmail's follow its own categories.
    pub(super) fn sorts_an_inbox(&self) -> bool {
        self.settings.on_accounts().any(|account| {
            self.settings.categories(account) == CategoryStyle::ImportantOther
                && account.kind() != AccountKind::Gmail
        })
    }

    /// Whether a Gmail account's inbox is divided so too.
    fn divides_gmail(&self) -> bool {
        self.settings.on_accounts().any(|account| {
            self.settings.categories(account) == CategoryStyle::ImportantOther
                && account.kind() == AccountKind::Gmail
        })
    }

    /// The senders always shown in one tab ("Always show in…"), in every account divided so.
    fn senders_in_tabs(&self) -> Vec<Sender> {
        let several = self.focused_accounts().nth(1).is_some();
        let mut senders: Vec<Sender> = self
            .focused_accounts()
            .filter_map(|account| Some((account, self.client_for(Some(&account.id))?)))
            .flat_map(|(account, client)| {
                let chosen = client.contacts().map(|c| c.chosen_senders());
                chosen
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |one| Sender {
                        account: account.id.clone(),
                        of: several.then(|| account.shown_name().to_string()),
                        address: one.address,
                        name: one.name,
                        other: one.category.is_other(),
                    })
            })
            .collect();
        senders.sort_by_key(|sender| sender.other);
        senders
    }
}
