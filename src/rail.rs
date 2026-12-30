//! The slim sidebar: a strip of icons at the window's left edge, left of the sidebar. The
//! accounts are at its top (every account's inbox, then each account's face with a dot while
//! it holds unread mail, then + to add one), and under them mail and the calendar. Each says
//! its name under the pointer, and does what its row in the sidebar does, through the same
//! functions.
//!
//! It stays when the sidebar is hidden or floats: the sidebar slides out from under it. Full
//! view hides both. Settings › Appearance › Sidebar turns it off, and says whether the
//! sidebar lists the accounts too (`sidebar_prefs.rs`).

use super::drag_threads::DraggedThreads;
use super::*;

/// How wide it is, with the line at its right.
pub(super) const RAIL: f32 = 56.;
/// An item: its side, an account's face, and a glyph; and the gap between items.
const ITEM: f32 = 36.;
const FACE: f32 = 26.;
const GLYPH: f32 = 19.;
const ITEM_GAP: f32 = 4.;
/// The room around the accounts in the group they share.
const GROUP_PAD: f32 = 4.;
/// Between the accounts and the parts of the app under them.
const GROUP_GAP: f32 = 14.;
/// The unread dot on an account, and the ring that sets it off from the face.
const UNREAD_DOT: f32 = 8.;
const UNREAD_RING: f32 = 1.5;

impl Mirador {
    /// Before each frame: it comes or goes as it is turned on or off, and with full view.
    pub(super) fn follow_rail(&mut self) {
        let open = self.sidebar_prefs.slim && self.focus_restore.is_none();
        if open == self.rail_open {
            return;
        }
        self.rail_open = open;
        // Nothing slides on the first frame (no frame kept yet).
        let slides = self.frame.is_some() && !crate::system::reduces_motion();
        self.rail_toggled = slides.then(std::time::Instant::now);
    }

    /// How much of it shows `ahead` seconds from now, following its slide.
    pub(super) fn rail_w(&self, ahead: f32) -> f32 {
        let to = if self.rail_open { 1. } else { 0. };
        match self.rail_toggled {
            Some(at) if self.rail_sliding() => {
                let eased = panel_ease((at.elapsed().as_secs_f32() + ahead) / PANEL_SLIDE_SECONDS);
                RAIL * (1. - to + (2. * to - 1.) * eased)
            }
            _ => RAIL * to,
        }
    }

    pub(super) fn rail_sliding(&self) -> bool {
        self.rail_toggled
            .is_some_and(|at| at.elapsed().as_secs_f32() < PANEL_SLIDE_SECONDS)
    }

    /// The room it takes from the list and the reading pane while it is on, in full view too,
    /// so that going in and out of that crosses none of `list::Narrow`'s steps.
    pub(super) fn rail_room(&self) -> f32 {
        if self.sidebar_prefs.slim { RAIL } else { 0. }
    }

    /// Where the panes beside the sidebar start, once nothing slides: right of the slim
    /// sidebar and the docked one, those that show.
    pub(super) fn side_room(&self) -> f32 {
        let rail = if self.rail_open { RAIL } else { 0. };
        rail + if self.sidebar_open { self.side_w() } else { 0. }
    }

    /// Where the traffic lights, and the controls beside them, are measured from, with the
    /// sidebar at `x` and `inset` from the window's edges: the window's own edge while it is
    /// docked, over the top of the slim sidebar, and its edge as it floats.
    pub(super) fn lights_x(&self, x: f32, inset: f32) -> f32 {
        x - self.rail_w(0.) * (1. - inset / FLOAT_INSET)
    }

    /// Whether `at` is over the slim sidebar or the sidebar: conversations dragged there
    /// shrink, so the rows and the faces show past them.
    pub(super) fn over_sides(&self, at: gpui::Point<gpui::Pixels>) -> bool {
        let x = from_screen(at.x);
        (0. ..self.rail_w(0.)).contains(&x)
            || self
                .sidebar_place(0.)
                .is_some_and(|place| (place.x..place.x + self.side_w()).contains(&x))
    }

    /// Its place in a window `height` tall, with its pane in it. Over the sidebar at `side`,
    /// which slides out from under it, and over the room the panes leave for both.
    pub(super) fn rail_slot(
        &self,
        t: &Theme,
        pane: &Entity<panes::PaneView>,
        side: Option<SidebarPlace>,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shown = self.rail_w(0.);
        if shown <= 0. {
            return None;
        }
        // See-through as the docked sidebar is. What is drawn under it is erased first: the
        // sidebar on its way, a floating one's shadow, and on Linux the window's own colour
        // (`erase::sidebar`).
        let erased = if cfg!(target_os = "linux") {
            t.sidebar.a < 1.
        } else {
            self.sidebar_sliding() || self.rail_sliding() || side.is_some_and(|s| s.inset > 0.)
        };
        // The desktop is blurred behind it and the sidebar together.
        let reach = side.map_or(0., |side| side.x + self.side_w()).max(shown);
        Some(
            div()
                .absolute()
                .left(dp(shown - RAIL))
                .top_0()
                .w(dp(RAIL))
                .h(dp(height))
                .occlude()
                .on_drag_move::<DraggedThreads>(cx.listener(
                    |this, event: &gpui::DragMoveEvent<_>, _, _| {
                        crate::glide::over_zone(this.over_sides(event.event.position));
                    },
                ))
                .when(erased, |d| {
                    d.child(crate::erase::rail(reach - (shown - RAIL), t.surface))
                })
                .child(panes::embed(pane))
                .into_any_element(),
        )
    }

    /// Everything in it, on the sidebar's colour.
    pub(super) fn rail(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        // The dots keep the app's own accent: the account shown tints the rest.
        let dot = t.in_sidebar().violet;
        let tinted = self.sidebar_tinted(t);
        let t = &tinted;
        let calendar = self.calendar.shown;
        #[cfg(target_os = "windows")]
        let glass = crate::wallpaper_windows::rail();
        #[cfg(not(target_os = "windows"))]
        let glass = None::<Div>;
        // The line at its right. The traffic lights reach over it while the sidebar is
        // docked, so there it starts under them.
        let top = SIDEBAR_TOP + search_clear();
        let line = if cfg!(target_os = "macos") && self.sidebar_open {
            top
        } else {
            0.
        };
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .size_full()
            .bg(t.sidebar)
            .children(glass)
            .child(
                div()
                    .absolute()
                    .right_0()
                    .top(dp(line))
                    .bottom_0()
                    .w(px(1.))
                    .bg(t.border),
            )
            .text_color(t.text)
            // The traffic lights' room, down to the line the search field starts on; dragging
            // here moves the window.
            .child(
                div()
                    .w_full()
                    .h(dp(top))
                    .flex_none()
                    .on_mouse_down(MouseButton::Left, drag_or_zoom),
            )
            .child(self.rail_accounts(t, dot, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .items_center()
                    .gap(dp(ITEM_GAP))
                    .pt(dp(GROUP_GAP))
                    .pb(dp(SIDEBAR_END))
                    .child(
                        rail_item(t, "rail-mail", t!("sidebar-mail"), "".into(), !calendar)
                            .child(part_icon(t, "mail", !calendar))
                            .on_click(cx.listener(|this, _, _, cx| this.leave_calendar(cx))),
                    )
                    .child(
                        rail_item(
                            t,
                            "rail-calendar",
                            t!("calendar-name"),
                            // The key goes there from the mail.
                            match calendar {
                                true => "".into(),
                                false => crate::shortcuts::label("go-calendar"),
                            },
                            calendar,
                        )
                        .child(part_icon(t, "calendar-days", calendar))
                        .on_click(cx.listener(|this, _, _, cx| this.show_calendar(cx))),
                    ),
            )
    }

    /// The accounts of the Space shown, in the sidebar's order, scrolling where the window
    /// is too short for them all; + stays under them.
    fn rail_accounts(&self, t: &Theme, dot: Hsla, cx: &mut Context<Self>) -> impl IntoElement {
        let accounts: Vec<_> = self.settings.space_accounts().collect();
        let several = accounts.len() >= 2;
        // ⌘1 to ⌘9, as `keyboard::Sidebar::numbered` has them: All inboxes first, with
        // several. They work over the mail, not over the calendar.
        let key = |n: usize| match n {
            1..=9 if !self.calendar.shown => {
                crate::shortcuts::glyph(&format!("secondary-{n}")).into()
            }
            _ => SharedString::default(),
        };
        let every = several.then(|| {
            let on = self.shows_mailbox(View::ALL_INBOXES);
            let unread = accounts.iter().map(|a| self.inbox_unread_of(&a.id)).sum();
            rail_item(t, "rail-all", t!("sidebar-all-inboxes"), key(1), on)
                .child(part_icon(t, "inbox", on))
                .map(|d| with_unread(d, t, dot, unread))
                // Conversations dropped here go back to their inboxes.
                .drag_over::<DraggedThreads>({
                    let hover = t.hover;
                    move |style, _, _, _| style.bg(hover)
                })
                .on_drop(cx.listener(|this, dragged: &DraggedThreads, window, cx| {
                    crate::glide::landed();
                    this.drop_threads(dragged, View::ALL_INBOXES, None, window, cx);
                }))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.leave_sidebar(cx);
                    this.go_to_row(SidebarRow::AllInboxes, cx)
                }))
        });
        let faces: Vec<AnyElement> = accounts
            .iter()
            .enumerate()
            .map(|(i, account)| {
                // Not under every account's mailboxes, nor over the calendar.
                let on = account.id == self.account_id
                    && !self.mailbox.is_every()
                    && !self.calendar.shown;
                let name = SharedString::from(account.shown_name().to_string());
                let face = super::menus::ringed_face(
                    &crate::data::account_initials(account),
                    &account.email,
                    self.photos.get(&account.id),
                    FACE,
                    self.account_ring(&account.id),
                );
                let (id, onto) = (account.id.clone(), account.id.clone());
                let hover = t.hover;
                let item = rail_item(
                    t,
                    ("rail-account", i),
                    name,
                    key(i + 1 + usize::from(several)),
                    on,
                )
                .child(face)
                .map(|d| with_unread(d, t, dot, self.account_row_unread(&account.id)))
                // Its own conversations dropped here go back to its inbox.
                .drag_over::<DraggedThreads>(move |style, _, _, _| style.bg(hover))
                .on_drop(
                    cx.listener(move |this, dragged: &DraggedThreads, window, cx| {
                        crate::glide::landed();
                        this.drop_threads(dragged, View::Inbox, Some(&onto), window, cx);
                    }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.leave_sidebar(cx);
                    this.go_to_row(SidebarRow::Account(id.clone()), cx)
                }));
                self.account_menu_row(item, &account.id, &None, cx)
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .items_center()
            .min_h(dp(0.))
            .p(dp(GROUP_PAD))
            .rounded(dp(ITEM / 2. + GROUP_PAD))
            .bg(t.hover)
            .when(!faces.is_empty(), |d| {
                d.child(
                    div()
                        .id("rail-accounts")
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(dp(ITEM_GAP))
                        .min_h(dp(0.))
                        .overflow_y_scroll()
                        .children(every)
                        .children(faces),
                )
            })
            .child(
                rail_item(
                    t,
                    "rail-add",
                    t!("sidebar-add-account"),
                    "".into(),
                    self.account_sheet_over_main(),
                )
                .mt(dp(if accounts.is_empty() { 0. } else { ITEM_GAP }))
                .child(icon("plus", 17., t.text2))
                .on_click(cx.listener(|this, _, _, cx| this.open_account_sheet(None, cx))),
            )
    }
}

/// A round button of the slim sidebar, lit while what it opens is `on`. Its name is its
/// tooltip, and what a screen reader says.
fn rail_item(
    t: &Theme,
    id: impl Into<gpui::ElementId>,
    name: SharedString,
    key: SharedString,
    on: bool,
) -> Stateful<Div> {
    let hover = t.hover;
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(dp(ITEM))
        .rounded_full()
        .cursor_pointer()
        .when(on, |d| d.bg(t.selected))
        .when(!on, |d| d.hover(move |s| s.bg(hover)))
        .press(t)
        .role(gpui::Role::Button)
        .aria_selected(on)
        .labelled_tip(t.dark, name, key)
}

/// The icon of a part of the app, in the accent while that part is shown.
fn part_icon(t: &Theme, name: &str, on: bool) -> gpui::Svg {
    icon(name, GLYPH, if on { t.violet } else { t.text2 })
}

/// `item` with a dot while it holds `unread` mail, which a screen reader hears as a count.
fn with_unread(item: Stateful<Div>, t: &Theme, dot: Hsla, unread: u32) -> Stateful<Div> {
    let count = (unread > 0).then(|| unread.to_string());
    item.when_some(count_said(count.as_deref(), true), |d, said| {
        d.aria_description(said).child(
            div()
                .absolute()
                .top(dp(1.))
                .right(dp(1.))
                .size(dp(UNREAD_DOT + 2. * UNREAD_RING))
                .rounded_full()
                .border(dp(UNREAD_RING))
                // Whole, however see-through the sidebar is, or the ring joins the dot.
                .border_color(t.solid_sidebar())
                .bg(dot),
        )
    })
}
