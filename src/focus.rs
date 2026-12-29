//! Focused and Other: where an account's inbox is divided in two
//! (`CategoryStyle::ImportantOther`), the list shows one half at a time, under two tabs over
//! it, and never the whole inbox: Inbox (and All inboxes, once every account in it is
//! divided) opens on Focused. In the sidebar and to the keys, both halves are the inbox.
//! Each half is a mailbox of its own (`View::Priority`, `View::Other`), so it is kept,
//! paged and counted as any other.

use super::*;
use crate::settings::{AccountRef, CategoryStyle, Settings};
use mirador_core::sorting::{Category, Rules};

/// The tabs, in the order shown.
pub(super) const TABS: [View; 2] = [View::Priority, View::Other];

/// Whether an inbox shows as the two tabs: `account`'s, or (`every`) All inboxes, once each
/// account of the Space shown is divided so. With one that is not, All inboxes stays one
/// list, as neither half would have that account's mail.
pub(super) fn divided(settings: &Settings, account: &str, every: bool) -> bool {
    let halves = |a: &AccountRef| settings.categories(a) == CategoryStyle::ImportantOther;
    if every {
        let mut accounts = settings.space_accounts().peekable();
        accounts.peek().is_some() && accounts.all(halves)
    } else {
        settings
            .accounts
            .iter()
            .find(|a| a.id == account)
            .is_some_and(halves)
    }
}

/// `base` for one account, or for every account as `like` is.
fn as_every(base: View, like: View) -> View {
    if like.is_every() {
        View::every(base)
    } else {
        base
    }
}

/// The mailbox `view` opens as: an inbox that is `divided` on its Focused tab.
pub(super) fn opens_as(settings: &Settings, account: &str, view: View) -> View {
    if view.base() == View::Inbox && divided(settings, account, view.is_every()) {
        as_every(View::Priority, view)
    } else {
        view
    }
}

/// The same where the window was left (at launch, in a Space): an inbox left on its Other
/// tab starts on Focused again.
pub(super) fn starts_as(settings: &Settings, account: &str, view: View) -> View {
    if view.base() == View::Other && divided(settings, account, view.is_every()) {
        as_every(View::Priority, view)
    } else {
        opens_as(settings, account, view)
    }
}

/// The category a sender's mail is put in to show in this tab from now on, as a message's
/// "Always show in…" does (`menus::menu_categories`).
fn category_in(tab: View) -> Category {
    match tab {
        View::Other => Category::Forums,
        _ => Category::Updates,
    }
}

impl Mirador {
    /// Whether the inbox on screen, or the one the sidebar would go to, shows as the tabs.
    pub(super) fn inbox_divided(&self, every: bool) -> bool {
        !self.is_demo() && divided(&self.settings, &self.account_id, every)
    }

    /// Whether the list has the tabs over it: one of them is what it shows.
    pub(super) fn focus_tabs(&self) -> bool {
        TABS.contains(&self.mailbox.base()) && self.inbox_divided(self.mailbox.is_every())
    }

    /// The two tabs as places to go to (the command bar's), where the inbox has them.
    pub(super) fn focus_places(&self) -> Vec<View> {
        let every = self.mailbox.is_every();
        TABS.into_iter()
            .filter(|_| self.inbox_divided(every))
            .map(|tab| as_every(tab, self.mailbox))
            .collect()
    }

    /// The mailbox `view` opens as (`opens_as`).
    pub(super) fn inbox_home(&self, view: View) -> View {
        if self.is_demo() {
            view
        } else {
            opens_as(&self.settings, &self.account_id, view)
        }
    }

    /// Where the inbox on screen is, when it is no longer that: one list that is divided by
    /// now, or a tab of All inboxes with an account in it that is not (added, turned on, or
    /// moved to this Space since). `None` when it is where it should be.
    pub(super) fn inbox_now(&self) -> Option<View> {
        let shown = self.mailbox;
        let view = if shown.is_every() && TABS.contains(&shown.base()) && !self.focus_tabs() {
            View::ALL_INBOXES
        } else {
            self.inbox_home(shown)
        };
        (view != shown && !self.is_demo()).then_some(view)
    }

    /// The mailbox whose row in the sidebar stands for `view`: a tab's is its inbox's.
    pub(super) fn sidebar_view(&self, view: View) -> View {
        if TABS.contains(&view.base()) && self.inbox_divided(view.is_every()) {
            as_every(View::Inbox, view)
        } else {
            view
        }
    }

    /// Whether `view` lists every account's inbox: All inboxes, or a tab of it.
    pub(super) fn all_inboxes_view(&self, view: View) -> bool {
        view.is_every() && self.sidebar_view(view) == View::ALL_INBOXES
    }

    /// `view` was just put on screen, its rows combined (`deduplicate_rows`) with this many
    /// unread copies hidden: All inboxes' number leaves them out, those of both tabs.
    pub(super) fn keep_overlap(&mut self, view: View, overlap: u32) {
        if !self.all_inboxes_view(view) {
            return;
        }
        if view == View::ALL_INBOXES && !self.inbox_divided(true) {
            self.duplicate_unread_overlap = overlap;
        } else {
            self.refresh_duplicate_overlap();
        }
    }

    /// Whether every account's inbox was listed whole in `view` (`all_inboxes_view`): only
    /// then does an empty list mean there is nothing in it.
    pub(super) fn all_inboxes_whole_in(&self, view: View) -> bool {
        if view == View::ALL_INBOXES {
            self.all_inboxes_whole
        } else {
            self.tabs_whole.contains(&view)
        }
    }

    /// Where a thread of an inbox with these labels opens from `inbox` (an inbox to go to):
    /// the tab that has it.
    pub(super) fn inbox_holding(&self, inbox: View, labels: &[String]) -> View {
        let home = self.inbox_home(inbox);
        let other = View::Other.holds(labels, None) == Some(true);
        if home != inbox && other {
            as_every(View::Other, inbox)
        } else {
            home
        }
    }

    /// Shows a tab of the inbox on screen.
    pub(super) fn show_focus_tab(&mut self, tab: View, cx: &mut Context<Self>) {
        let view = as_every(tab, self.mailbox);
        if !self.focus_tabs() || view == self.mailbox {
            return;
        }
        // Its highlight slides there, as Unread's does.
        self.filter_gen += 1;
        self.filter_switched = Some(std::time::Instant::now());
        self.select_mailbox(view, cx);
    }

    /// The unread threads of a tab of the inbox on screen, for its number.
    pub(super) fn focus_tab_unread(&self, tab: View) -> usize {
        let view = as_every(tab, self.mailbox);
        if view == self.mailbox {
            self.unread_shown()
        } else {
            self.server_unread(view)
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0)
        }
    }

    /// Settings › Appearance › Focused Inbox: divides every account's inbox, or no longer
    /// (`Settings::set_focused_inbox`). Each connection is told, and the inbox on screen
    /// becomes its Focused tab, or one list again.
    pub(super) fn set_focused_inbox(&mut self, on: bool, cx: &mut Context<Self>) {
        self.settings.set_focused_inbox(on);
        self.save_settings(cx);
        let ids: Vec<String> = self
            .settings
            .accounts
            .iter()
            .map(|a| a.id.clone())
            .collect();
        self.inbox_categories_changed(&ids, cx);
    }

    /// The same for one account: its own switch, under that one
    /// (`Settings::set_account_focused`).
    pub(super) fn set_account_focused(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        self.settings.set_account_focused(id, on);
        self.save_settings(cx);
        self.inbox_categories_changed(&[id.to_string()], cx);
    }

    /// Settings › Appearance › Focused Inbox: how strict Focused is and what goes to Other
    /// (`Settings::inbox_sorting`), for every account divided so. Their kept mail is sorted
    /// again at once, and what is on screen with it.
    pub(super) fn change_sorting(
        &mut self,
        change: impl FnOnce(&mut Rules),
        cx: &mut Context<Self>,
    ) {
        let before = self.settings.inbox_sorting;
        change(&mut self.settings.inbox_sorting);
        if self.settings.inbox_sorting == before {
            return;
        }
        self.save_settings(cx);
        self.rules_changed(cx);
    }

    /// The rules the inboxes are sorted by changed (`Settings::inbox_sorting`), here or in
    /// settings brought in from a file.
    pub(super) fn rules_changed(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = self
            .settings
            .accounts
            .iter()
            .map(|a| a.id.clone())
            .collect();
        for id in &ids {
            self.sorting_changed(id);
        }
        self.sort_kept_again(ids, cx);
        cx.notify();
    }

    /// Sorts these accounts' kept inbox again (`mailstore::sort_again`), then shows it as it
    /// is. Of changes made quickly one after the other, the list waits for the last.
    pub(super) fn sort_kept_again(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        if self.is_demo() {
            return;
        }
        self.sortings += 1;
        let sorting = self.sortings;
        let kept: Vec<_> = ids
            .iter()
            .filter_map(|id| Some((self.client_for(Some(id))?, self.db_of(id)?)))
            .collect();
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                let began = std::time::Instant::now();
                let mut moved = 0;
                for (client, db) in kept {
                    match mirador_core::mailstore::sort_again(&*client, &db) {
                        Ok(threads) => moved += threads.len(),
                        // The next check does it, when this could not.
                        Err(error) => {
                            eprintln!("mirador: the kept inbox was not sorted again: {error:#}")
                        }
                    }
                }
                let took = began.elapsed().as_millis();
                eprintln!("mirador: inbox sorted again, {moved} threads moved in {took} ms");
            })
            .await;
            this.update(cx, |this, cx| {
                if this.sortings == sorting {
                    this.show_stored_again(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The accounts divided into Focused and Other, whose senders can be put in one of them
    /// (`gmail_sorting::sorts`).
    pub(super) fn focused_accounts(&self) -> impl Iterator<Item = &AccountRef> {
        self.settings.on_accounts().filter(|account| {
            self.settings.categories(account) == CategoryStyle::ImportantOther
                && crate::gmail_sorting::sorts(&self.settings, account)
        })
    }

    /// Puts a sender's mail in a tab from now on (`None`: back to where their mail says), in
    /// one account, as the settings' list of them does.
    pub(super) fn choose_sender(
        &mut self,
        account: String,
        address: String,
        tab: Option<View>,
        cx: &mut Context<Self>,
    ) {
        let Some(client) = self.client_for(Some(&account)) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                client.choose_category(&address, tab.map(category_in));
            })
            .await;
            this.update(cx, |this, cx| this.sort_kept_again(vec![account], cx))
                .ok();
        })
        .detach();
    }

    /// The inbox categories of these accounts changed: their connections sort their inbox,
    /// or no longer, and what is on screen is a mailbox that is there now.
    pub(super) fn inbox_categories_changed(&mut self, ids: &[String], cx: &mut Context<Self>) {
        for id in ids {
            self.sorting_changed(id);
        }
        if self.is_demo() {
            cx.notify();
            return;
        }
        let open = self.mailbox;
        let gone = mailbox::in_split(open.base())
            && open.base() != View::Inbox
            && !self.shown_split().contains(&open.base());
        let view = if gone {
            self.inbox_home(as_every(View::Inbox, open))
        } else {
            self.inbox_now().unwrap_or(open)
        };
        // An account left on its inbox (or on every account's) opens on it as it is now.
        self.left_views.retain(|id, left| {
            let on = left.mailbox();
            !mailbox::in_split(on.base()) || !(on.is_every() || ids.contains(id))
        });
        if view != open {
            self.select_mailbox(view, cx);
        }
        if self.mailbox.is_every() || ids.contains(&self.account_id) {
            self.reload(cx);
        }
        cx.notify();
    }
}

/// How the tabs are drawn in the header (`HeaderFit`): each one's width with its word and
/// number, and whether there is room for the numbers.
pub(super) struct TabsLook {
    widths: [f32; 2],
    counted: bool,
}

/// Between the tabs and Unread, which narrows either of them.
const UNREAD_GAP: f32 = 6.;

impl TabsLook {
    /// The header's switch with words, and as icons alone (`HeaderFit::new`).
    pub(super) fn switch(&self) -> (f32, f32) {
        let unread = UNREAD_GAP + list::FILTER_ICON_W;
        (
            self.widths[0] + 2. + self.widths[1] + unread,
            2. * list::FILTER_ICON_W + 2. + unread,
        )
    }
}

/// A tab's number as shown: none for none, and never so long that its word has no room.
fn number(unread: usize) -> Option<String> {
    match unread {
        0 => None,
        1..=999 => Some(unread.to_string()),
        _ => Some("999+".to_string()),
    }
}

impl Mirador {
    /// How the tabs fit in `room` beside the queue's pill (`pill`, its width with words) and
    /// Compose: with their numbers where they do.
    pub(super) fn tabs_look(&self, room: f32, pill: Option<f32>, cx: &App) -> TabsLook {
        let widths = |counted: bool| {
            TABS.map(|tab| {
                let word = text_width(&self.title(tab), 13.5, crate::theme::SANS, cx);
                let count = number(self.focus_tab_unread(tab)).filter(|_| counted);
                9. + word + count.map_or(0., |n| 6. + 7. * n.len() as f32) + 9.
            })
        };
        let look = TabsLook {
            widths: widths(true),
            counted: true,
        };
        let rest =
            list::HeaderFit::pill(pill, false) + list::HEADER_GAP + list::ComposeLook::Icon.width();
        if look.switch().0 + rest <= room {
            return look;
        }
        TabsLook {
            widths: widths(false),
            counted: false,
        }
    }

    /// The tabs over Inbox zero, where the list and its header are gone: in the header's
    /// place, so one with nothing in it still leads to the other. In white over the sky, as
    /// its Compose is (`zero_compose`), and coming in with it (`shown`).
    pub(super) fn zero_tabs(&self, shown: f32, cx: &mut Context<Self>) -> Option<Div> {
        let white = |alpha| c(0xffffff, alpha);
        let t = Theme {
            text: white(0.9),
            text2: white(0.6),
            faint: white(0.6),
            selected: white(0.14),
            hover: white(0.08),
            ..Theme::dark()
        };
        let tabs = self.tabs_alone(&t, cx)?;
        Some(
            tabs.top(dp(10. + crate::arrival::drop_for(shown)))
                .opacity(shown),
        )
    }

    /// A page shown in place of the list (nothing listed, or it did not load), with the
    /// tabs over it where the list's header has them.
    pub(super) fn under_tabs(
        &self,
        t: &Theme,
        page: gpui::AnyElement,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some(tabs) = self.tabs_alone(t, cx) else {
            return page;
        };
        div()
            .relative()
            .flex()
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .child(page)
            .child(tabs)
            .into_any_element()
    }

    /// The two tabs where the list's header has them, with no list under them.
    fn tabs_alone(&self, t: &Theme, cx: &mut Context<Self>) -> Option<Div> {
        if !self.focus_tabs() {
            return None;
        }
        let look = self.tabs_look(f32::INFINITY, None, cx);
        Some(
            div()
                .absolute()
                .top(dp(10.))
                .left(dp(list::LIST_LEFT))
                .child(self.focus_tab_list(t, &look, true, true, cx)),
        )
    }

    /// Focused and Other over the list, in place of All and Unread, and Unread beside them
    /// as an icon that is on or off. `words`: there is room for theirs (`HeaderFit`).
    pub(super) fn focus_header(
        &self,
        t: &Theme,
        look: &TabsLook,
        words: bool,
        listening: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        // Unread narrows the tab shown. With nothing unread it can't be turned on.
        let hover = t.hover;
        let on = self.unread_only;
        let off = !on && self.unread_shown() == 0;
        let color = match (on, off) {
            (true, _) => t.text,
            (_, true) => t.faint,
            _ => t.text2,
        };
        let word = t!("list-filter-unread");
        div()
            .flex()
            .flex_none()
            .child(self.focus_tab_list(t, look, words, listening, cx))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .ml(dp(UNREAD_GAP))
                    .w(dp(list::FILTER_ICON_W))
                    .h(dp(30.))
                    .rounded(dp(8.))
                    .own_press()
                    .when(on, |d| d.bg(t.selected))
                    .when(!on && !off, |d| d.hover(move |s| s.bg(hover)))
                    .child(icon("mail-dot", 16., color))
                    .id("filter-unread")
                    .role(gpui::Role::Button)
                    .aria_label(word.clone())
                    .aria_toggled(if on {
                        gpui::Toggled::True
                    } else {
                        gpui::Toggled::False
                    })
                    .aria_disabled(off)
                    .tooltip(tip(t.dark, word, ""))
                    .when(!off, |d| {
                        d.cursor_pointer().on_click(
                            cx.listener(move |this, _, _, cx| this.set_unread_only(!on, cx)),
                        )
                    }),
            )
            .into_any_element()
    }

    /// The two tabs, the one shown lit.
    fn focus_tab_list(
        &self,
        t: &Theme,
        look: &TabsLook,
        words: bool,
        listening: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let widths = if words {
            look.widths
        } else {
            [list::FILTER_ICON_W; 2]
        };
        let shown = usize::from(self.mailbox.base() == View::Other);
        let spot = |tab: usize| match tab {
            0 => (0., widths[0]),
            _ => (widths[0] + 2., widths[1]),
        };
        let pill = div()
            .absolute()
            .top_0()
            .h(dp(30.))
            .rounded(dp(8.))
            .bg(t.selected);
        let pill = crate::ui::sliding_pill(
            pill,
            ("filter-pill", self.filter_gen),
            0.,
            spot(1 - shown),
            spot(shown),
            self.filter_switched.filter(|_| self.filter_gen > 0),
        );
        let hover = t.hover;
        let tabs = TABS.into_iter().enumerate().map(|(at, tab)| {
            let active = at == shown;
            let color = if active { t.text } else { t.text2 };
            let (name, count) = (self.title(tab), number(self.focus_tab_unread(tab)));
            let tip_words = match &count {
                Some(n) => format!("{name} · {n}"),
                None => name.to_string(),
            };
            let counted = count.clone().filter(|_| look.counted);
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(dp(6.))
                .w(dp(widths[at]))
                .h(dp(30.))
                .rounded(dp(8.))
                .text_size(dp(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color)
                .own_press()
                .when(!active, |d| d.hover(move |s| s.bg(hover)))
                .map(|d| match words {
                    true => d
                        .child(name.clone())
                        .children(counted.map(|n| mono(n, t.faint))),
                    false => d.child(icon(sidebar::category_icon(tab), 16., color)),
                })
                .id(("focus-tab", at))
                .role(gpui::Role::Tab)
                .aria_label(name)
                .when_some(count, |d, n| d.aria_value(n))
                .aria_selected(active)
                .when(!words, |d| d.tooltip(tip(t.dark, tip_words, "")))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.show_focus_tab(tab, cx)))
        });
        let tabs: Vec<_> = tabs.collect();
        div()
            .id("list-filters")
            .role(gpui::Role::TabList)
            .when(listening, |d| d.aria_label(t!("list-filters-a11y")))
            .relative()
            .flex()
            .flex_none()
            .gap(dp(2.))
            .child(pill)
            .children(tabs)
            .into_any_element()
    }

    /// Whoever wrote in the thread at `row`, when it is one person or program alone, whose
    /// mail can be put in Focused or Other for good, and which of the two has it now: an
    /// inbox thread of an account divided so, that Mirador sorts (`gmail_sorting::sorts`).
    /// With several people in it, each message's own menu says whose mail goes where.
    fn focus_sender(&self, row: usize) -> Option<(mail::Person, Arc<mail::Client>, View)> {
        let mail = self.mails.get(row)?;
        let of = self.account_of(mail);
        let account = self.account_ref(of)?;
        let holds = |tab: View| tab.holds(&mail.labels, None) == Some(true);
        if self.is_demo()
            || self.settings.categories(account) != CategoryStyle::ImportantOther
            || !crate::gmail_sorting::sorts(&self.settings, account)
        {
            return None;
        }
        // The tab on screen has it, whatever its row was last told.
        let now = TABS
            .into_iter()
            .find(|tab| self.focus_tabs() && self.mailbox.base() == *tab)
            .or_else(|| TABS.into_iter().find(|tab| holds(*tab)))?;
        let mut others = mail
            .cast
            .senders
            .iter()
            .filter(|person| !account.owns(person.address.trim()));
        let sender = others.next().cloned()?;
        if others.next().is_some() || !mail::is_address(sender.address.trim()) {
            return None;
        }
        Some((sender, self.client_for(Some(of))?, now))
    }

    /// The tab the row menu offers to always show these threads' senders in: the one they
    /// are not in. `None` when it can't be offered for each of them.
    pub(super) fn focus_choice(&self, rows: &[usize]) -> Option<View> {
        let mut now = None;
        for &row in rows {
            let (.., tab) = self.focus_sender(row)?;
            if now.is_some_and(|now| now != tab) {
                return None;
            }
            now = Some(tab);
        }
        Some(match now? {
            View::Other => View::Priority,
            _ => View::Other,
        })
    }

    /// Puts all mail of these threads' senders in `tab`, now and from now on.
    pub(super) fn always_show_in(&mut self, rows: &[usize], tab: View, cx: &mut Context<Self>) {
        let category = category_in(tab);
        let mut accounts: Vec<String> = Vec::new();
        let mut senders: Vec<(mail::Person, Arc<mail::Client>)> = Vec::new();
        for &row in rows {
            let Some((sender, client, _)) = self.focus_sender(row) else {
                continue;
            };
            let account = self.account_of(&self.mails[row]);
            if !accounts.iter().any(|a| a == account) {
                accounts.push(account.to_string());
            }
            let same = |(known, on): &(mail::Person, Arc<mail::Client>)| {
                known.address.eq_ignore_ascii_case(&sender.address) && Arc::ptr_eq(on, &client)
            };
            if !senders.iter().any(same) {
                senders.push((sender, client));
            }
        }
        let Some((first, _)) = senders.first() else {
            return;
        };
        let (name, n) = (short(first.label(), 32), senders.len());
        let said = match tab {
            View::Other => t!("actions-always-in-other", name = name, n = n),
            _ => t!("actions-always-in-focused", name = name, n = n),
        };
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                for (sender, client) in senders {
                    let address = sender.address.trim().to_lowercase();
                    client.choose_category(&address, Some(category));
                }
            })
            .await;
            this.update(cx, |this, cx| {
                this.sort_kept_again(accounts, cx);
                // Still said once the list is in again, without their mail.
                this.tell(said);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "focus_tests.rs"]
mod window_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(styles: &[CategoryStyle]) -> Settings {
        let mut settings = Settings::default();
        for (i, style) in styles.iter().enumerate() {
            let account = format!(r#"{{"id":"a{i}","email":"a{i}@example.com"}}"#);
            settings
                .accounts
                .push(serde_json::from_str(&account).expect("an account"));
            settings.inbox_categories.insert(format!("a{i}"), *style);
        }
        settings
    }

    #[test]
    fn an_inbox_opens_on_focused_only_where_it_is_divided() {
        use CategoryStyle::{Categories, ImportantOther, Off};
        let both = settings(&[ImportantOther, ImportantOther]);
        let every = View::every(View::Priority);
        assert_eq!(opens_as(&both, "a0", View::Inbox), View::Priority);
        assert_eq!(opens_as(&both, "a0", View::ALL_INBOXES), every);
        // Any other mailbox is itself, a tab too, but where the window starts.
        assert_eq!(opens_as(&both, "a0", View::Other), View::Other);
        assert_eq!(opens_as(&both, "a0", View::Starred), View::Starred);
        assert_eq!(starts_as(&both, "a0", View::Other), View::Priority);
        assert_eq!(starts_as(&both, "a0", View::every(View::Other)), every);
        assert_eq!(starts_as(&both, "a0", View::Inbox), View::Priority);
        assert_eq!(starts_as(&both, "a0", View::Drafts), View::Drafts);
        // One of two is: its own inbox alone, so All inboxes leaves out nobody's mail.
        for one in [Off, Categories] {
            let some = settings(&[ImportantOther, one]);
            assert_eq!(opens_as(&some, "a0", View::Inbox), View::Priority);
            assert_eq!(opens_as(&some, "a1", View::Inbox), View::Inbox);
            assert_eq!(opens_as(&some, "a0", View::ALL_INBOXES), View::ALL_INBOXES);
            assert_eq!(starts_as(&some, "a1", View::Other), View::Other);
        }
        let none = settings(&[]);
        assert_eq!(opens_as(&none, "", View::Inbox), View::Inbox);
        assert_eq!(opens_as(&none, "", View::ALL_INBOXES), View::ALL_INBOXES);
    }
}
