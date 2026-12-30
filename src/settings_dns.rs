//! Settings › Privacy & Security › Profile Pictures: whether picture lookups go to a
//! resolver over an encrypted connection, and which one: a public one, or the user's own at
//! an address they type. A pick is in effect at once, then asked whether it answers from
//! here, because while it does not no picture is found.

use super::*;
use gpui::Role;
use mirador_core::private_net::{BadAddress, NoAnswer, Provider, Server};
use mirador_core::settings::DnsChoice;

/// What the rows show beyond the saved settings.
pub(super) struct DnsPane {
    /// The address of the user's own server, as typed.
    pub(super) address: Entity<TextInput>,
    /// The saved address the field was last filled with.
    filled_with: Option<String>,
    /// Custom was picked with no address saved yet: the one picked before is still asked.
    choosing: bool,
    /// Why the address typed was not saved.
    refused: Option<BadAddress>,
    /// The server last asked whether it answers, and what came of it: None while it is
    /// being asked.
    asked: Option<(Server, Option<Result<(), NoAnswer>>)>,
}

impl DnsPane {
    pub(super) fn new(address: Entity<TextInput>) -> Self {
        Self {
            address,
            filled_with: None,
            choosing: false,
            refused: None,
            asked: None,
        }
    }

    #[cfg(test)]
    pub(super) fn refused(&self) -> Option<BadAddress> {
        self.refused
    }
}

/// A provider in the list: its name, and the address people know it by.
fn listed(provider: Provider) -> String {
    format!("{} ({})", provider.name(), provider.known_as())
}

/// What a server is called in a sentence: a provider's name, or its host.
fn called(choice: &DnsChoice) -> String {
    match choice {
        DnsChoice::Provider(provider) => provider.name().to_string(),
        DnsChoice::Custom(server) => server.host().to_string(),
    }
}

/// Asks a server whether it answers. Tests say what comes of it (`tests::ANSWER`).
#[cfg(not(test))]
fn ask(server: &Server) -> Result<(), NoAnswer> {
    mirador_core::private_net::check(server)
}

#[cfg(test)]
fn ask(server: &Server) -> Result<(), NoAnswer> {
    tests::answer(server)
}

/// Why an address was not saved, in the field's own words.
fn refusal(why: BadAddress) -> SharedString {
    match why {
        BadAddress::Empty => t!("settings-dns-address-empty"),
        BadAddress::NotEncrypted => t!("settings-dns-address-plain"),
        BadAddress::NotSupported => t!("settings-dns-address-unsupported"),
        BadAddress::Invalid => t!("settings-dns-address-invalid"),
    }
}

impl SettingsWindow {
    /// The group's rows: the switch, and while it is on, the server and its address.
    pub(super) fn picture_privacy(&mut self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let settings = &self.owner.read(cx).settings;
        let (on, choice, kept) = (
            settings.secure_dns,
            settings.dns_choice(),
            settings.dns_custom.clone(),
        );
        if self.dns.filled_with.as_ref() != Some(&kept) {
            self.dns.address.update(cx, |input, cx| {
                input.set_label(t!("settings-dns-address"));
                input.set(kept.clone(), usize::MAX, cx);
            });
            self.dns.filled_with = Some(kept);
            self.dns.refused = None;
        }
        let mut rows = vec![self.toggle(
            t,
            setting!(
                Privacy,
                "secure-dns",
                "settings-encrypted-dns",
                "settings-encrypted-dns-detail",
                keywords = ["doh", "dot", "dns over https", "dns over tls", "resolver"]
            ),
            on,
            cx,
            |n| n.settings.secure_dns = !n.settings.secure_dns,
        )];
        // Declared for the search whether or not they show: it goes to the switch then.
        let server = setting!(
            Privacy,
            "dns-server",
            "settings-dns-server",
            "settings-dns-server-detail",
            keywords = [
                "doh",
                "dot",
                "resolver",
                "1.1.1.1",
                "8.8.8.8",
                "9.9.9.9",
                "cloudflare",
                "google",
                "quad9",
                "adguard",
                "control d",
                "dns4eu",
                "opendns",
                "nextdns",
                "custom"
            ],
            target_id = |n| if n.settings.secure_dns {
                "dns-server".into()
            } else {
                "secure-dns".into()
            }
        );
        let address = setting!(
            Privacy,
            "dns-address",
            "settings-dns-address",
            "settings-dns-address-detail",
            keywords = ["doh", "dot", "custom dns", "nextdns", "url"],
            target_id = |n| if n.settings.secure_dns {
                "dns-server".into()
            } else {
                "secure-dns".into()
            }
        );
        if on {
            rows.push(self.dns_server_row(t, server, &choice, cx));
            if self.dns.choosing || matches!(choice, DnsChoice::Custom(_)) {
                rows.push(self.dns_address_row(t, address, cx));
            }
        }
        group(t, Some(&t!("settings-pictures")), rows)
    }

    /// The list of servers, and under it what is known of the one asked.
    fn dns_server_row(
        &self,
        t: &Theme,
        setting: &'static SettingMeta,
        choice: &DnsChoice,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let custom = t!("settings-dns-custom");
        let mut options: Vec<String> = Provider::ALL.into_iter().map(listed).collect();
        options.push(custom.to_string());
        let options: Vec<&str> = options.iter().map(String::as_str).collect();
        let selected = match choice {
            DnsChoice::Provider(provider) if !self.dns.choosing => Provider::ALL
                .iter()
                .position(|p| p == provider)
                .unwrap_or_default(),
            _ => Provider::ALL.len(),
        };
        let row = self.setting_row(t, setting, |id| {
            self.choice_list(t, id, &options, selected, cx, |this, i, cx| {
                this.pick_dns(Provider::ALL.get(i).copied(), cx)
            })
        });
        let (says, color) = match self.dns_status(choice) {
            Some((says, Tone::Plain)) => (says, t.text3),
            Some((says, Tone::Good)) => (says, t.mint),
            Some((says, Tone::Bad)) => (says, t.amber),
            None => return row,
        };
        div()
            .child(row)
            .child(
                div().px(dp(16.)).pb(dp(12.)).child(
                    meta(says.clone(), color)
                        .id("dns-status")
                        .role(Role::Status)
                        .aria_live(gpui::Live::Polite)
                        .aria_label(says),
                ),
            )
            .into_any_element()
    }

    /// What to say of the server asked, if anything is known of it.
    fn dns_status(&self, choice: &DnsChoice) -> Option<(SharedString, Tone)> {
        let server = called(choice);
        if self.dns.choosing {
            return Some((t!("settings-dns-not-saved", server = server), Tone::Plain));
        }
        let (asked, answer) = self.dns.asked.as_ref()?;
        if *asked != choice.clone().server() {
            return None;
        }
        Some(match answer {
            None => (t!("settings-dns-asking", server = server), Tone::Plain),
            Some(Ok(())) => (t!("settings-dns-answers", server = server), Tone::Good),
            Some(Err(NoAnswer::Unreachable)) => {
                (t!("settings-dns-unreachable", server = server), Tone::Bad)
            }
            Some(Err(NoAnswer::Certificate)) => {
                (t!("settings-dns-certificate", server = server), Tone::Bad)
            }
            Some(Err(NoAnswer::NotDns)) if asked.is_https() => (
                t!("settings-dns-no-answer-https", server = server),
                Tone::Bad,
            ),
            Some(Err(NoAnswer::NotDns)) => {
                (t!("settings-dns-no-answer", server = server), Tone::Bad)
            }
        })
    }

    fn dns_address_row(
        &self,
        t: &Theme,
        setting: &'static SettingMeta,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let refused = self.dns.refused;
        let focus = self.dns.address.read(cx).focus_handle(cx);
        stacked_row(
            t,
            &setting.label(),
            &setting.detail(),
            div()
                .flex()
                .flex_col()
                .gap(dp(6.))
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(8.))
                        .w_full()
                        .child(
                            settings_ai::field_box(t, refused.is_some())
                                .flex_1()
                                .min_w(dp(0.))
                                .child(self.dns.address.clone())
                                .child(self.stops.reveal_for(&focus, 9., t)),
                        )
                        .child(
                            button(t, ButtonKind::Secondary, &t!("settings-dns-save"), None)
                                .id("dns-save")
                                .a11y_button(t!("settings-dns-save"))
                                .stop(self.stops.get("dns-save", cx), t)
                                .h(dp(34.))
                                .press_soft()
                                .on_click(cx.listener(|this, _, _, cx| this.save_dns(cx))),
                        ),
                )
                .children(refused.map(|why| {
                    let says = refusal(why);
                    meta(says.clone(), t.error)
                        .id("dns-address-refused")
                        .role(Role::Alert)
                        .aria_live(gpui::Live::Assertive)
                        .aria_label(says)
                })),
        )
    }

    /// A server picked in the list: a provider, or the user's own (None), which is asked at
    /// once when an address was saved before, and otherwise once one is.
    pub(super) fn pick_dns(&mut self, provider: Option<Provider>, cx: &mut Context<Self>) {
        self.dns.refused = None;
        self.dns.choosing = false;
        match provider {
            Some(provider) => self.set(cx, |n| n.settings.set_dns_provider(provider)),
            None => {
                let own = self.owner.read(cx).settings.dns_custom_server();
                let Some(own) = own else {
                    self.dns.choosing = true;
                    self.pending_focus = Some(self.dns.address.read(cx).focus_handle(cx));
                    cx.notify();
                    return;
                };
                self.set(cx, |n| n.settings.set_dns_custom(&own));
            }
        }
        self.check_dns(cx);
    }

    /// Save, or Return in the field: the address typed is asked from now on.
    pub(super) fn save_dns(&mut self, cx: &mut Context<Self>) {
        match Server::parse(&self.dns.address.read(cx).text()) {
            Ok(server) => {
                self.dns.choosing = false;
                self.dns.refused = None;
                // The field shows it as it is kept.
                self.dns.filled_with = None;
                self.set(cx, |n| n.settings.set_dns_custom(&server));
                self.check_dns(cx);
            }
            Err(why) => {
                self.dns.refused = Some(why);
                cx.notify();
            }
        }
    }

    /// The address was typed in: why the last was refused is no longer so.
    pub(super) fn dns_address_changed(&mut self, cx: &mut Context<Self>) {
        if self.dns.refused.take().is_some() {
            cx.notify();
        }
    }

    /// Asks the server now in use whether it answers, off the main thread. The sample data
    /// never goes to the network.
    fn check_dns(&mut self, cx: &mut Context<Self>) {
        let owner = self.owner.read(cx);
        let server = owner.settings.dns_choice().server();
        if owner.is_demo() {
            self.dns.asked = None;
            return;
        }
        self.dns.asked = Some((server.clone(), None));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let asked = server.clone();
            let answer = cx
                .background_executor()
                .spawn(async move { ask(&asked) })
                .await;
            this.update(cx, |this, cx| {
                // Another was picked meanwhile: its own answer is on the way.
                let Some((of, kept)) = &mut this.dns.asked else {
                    return;
                };
                if *of != server {
                    return;
                }
                *kept = Some(answer);
                // Pictures the server before could not find are asked for again.
                if answer.is_ok() {
                    this.owner.update(cx, |n, cx| {
                        n.pictures.reset(&n.settings.avatar_order());
                        cx.notify();
                    });
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// How a line about the server is coloured. What it says never depends on it.
enum Tone {
    Plain,
    Good,
    Bad,
}

#[cfg(test)]
pub(in crate::app) mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    thread_local! {
        /// What every server asked on this thread gives.
        pub(in crate::app) static ANSWER: Cell<Result<(), NoAnswer>> = const { Cell::new(Ok(())) };
        /// The servers asked whether they answer, in order.
        pub(in crate::app) static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn answer(server: &Server) -> Result<(), NoAnswer> {
        ASKED.with(|asked| asked.borrow_mut().push(server.address()));
        ANSWER.get()
    }

    #[test]
    fn every_server_in_the_list_is_told_from_the_others() {
        let mut names: Vec<String> = Provider::ALL.into_iter().map(listed).collect();
        assert_eq!(names[0], "Cloudflare (1.1.1.1)");
        names.sort();
        names.dedup();
        assert_eq!(names.len(), Provider::ALL.len());
    }

    #[test]
    fn a_server_of_the_users_own_is_called_by_its_host_alone() {
        // The rest of the address may be a profile's id.
        let own = Server::parse("https://dns.nextdns.io/abc123").unwrap();
        assert_eq!(called(&DnsChoice::Custom(own)), "dns.nextdns.io");
        assert_eq!(called(&DnsChoice::Provider(Provider::Quad9)), "Quad9");
    }

    #[test]
    fn every_refusal_says_its_own_reason() {
        let all = [
            BadAddress::Empty,
            BadAddress::NotEncrypted,
            BadAddress::NotSupported,
            BadAddress::Invalid,
        ];
        let said: std::collections::HashSet<SharedString> = all.into_iter().map(refusal).collect();
        assert_eq!(said.len(), all.len());
    }
}
