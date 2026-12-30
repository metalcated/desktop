//! The main window's panes (the sidebar, the list and the reading pane), each a view of its
//! own so that scrolling one draws only that one.
//!
//! GPUI draws a view again when it is notified, and a scroll (a hover, an element's own
//! animation) notifies the view it happened in. With the whole window one view, every step
//! of a scroll built and laid out the sidebar, the list and the conversation. Here each pane
//! is cached (`Entity::cached`): it keeps last frame's drawing until it is notified, or its
//! place, clip or text style changes.
//!
//! `Mirador` keeps all the state, and each pane draws with its methods, so their listeners
//! are bound to it as before. A pane watches it: any change to `Mirador` (its `cx.notify()`,
//! a frame it asks for) draws every pane again, as it did when they were one view.
//!
//! Each pane is a landmark for screen readers (`Landmark`): the sidebar a `Navigation`, the
//! list a `Region`, the reading pane the window's `Main`. (GPUI draws cached views again
//! while a screen reader is on, so a pane kept from the last frame stays in the tree.)

use super::Mirador;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, Subscription, WeakEntity, Window, div,
};

/// How a pane is drawn: one of `Mirador`'s, with its context.
type Draw = fn(&mut Mirador, &mut Window, &mut Context<Mirador>) -> AnyElement;

/// What a screen reader calls a pane, and what kind of landmark it is. The id is its
/// element id and its `accessibility_id` (AXIdentifier, AutomationId), stable for UI
/// automation; the areas' own elements nest in it.
#[derive(Clone, Copy)]
pub(super) struct Landmark {
    pub id: &'static str,
    pub role: Role,
    pub label: fn() -> SharedString,
}

/// The sidebar: the mailboxes, labels and Spaces.
pub(super) const SIDEBAR: Landmark = Landmark {
    id: "sidebar",
    role: Role::Navigation,
    label: || t!("settings-sidebar"),
};
/// The slim sidebar: the accounts, mail and the calendar, as icons.
pub(super) const RAIL: Landmark = Landmark {
    id: "slim-sidebar",
    role: Role::Navigation,
    label: || t!("settings-sidebar-slim"),
};
/// The list of conversations.
pub(super) const LIST: Landmark = Landmark {
    id: "thread-list",
    role: Role::Region,
    label: || t!("app-list-a11y"),
};
/// The reading pane: the open conversation, or what stands in for one.
pub(super) const READER: Landmark = Landmark {
    id: "reader",
    role: Role::Main,
    label: || t!("settings-reading-pane"),
};

/// One pane: drawn by `Mirador`, and again whenever `Mirador` changes.
pub(super) struct PaneView {
    mirador: WeakEntity<Mirador>,
    draw: Draw,
    landmark: Landmark,
    _watch: Subscription,
}

impl PaneView {
    fn new(
        mirador: &Entity<Mirador>,
        draw: Draw,
        landmark: Landmark,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| Self {
            mirador: mirador.downgrade(),
            draw,
            landmark,
            _watch: cx.observe(mirador, |_, _, cx| cx.notify()),
        })
    }
}

impl Render for PaneView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draw = self.draw;
        // With the main window's desk in use, as the window's own render has it: the pane
        // is drawn after that render has given it back (`desk.rs`), and another window
        // with the keyboard would lend this one its composer.
        let content = self
            .mirador
            .update(cx, |mirador, cx| {
                mirador.on_desk(None, cx, |mirador, cx| draw(mirador, window, cx))
            })
            .ok();
        // As the room it is given (a cached view is laid out by its style, not its content),
        // and a row, as the panes were in the window's.
        let landmark = self.landmark;
        div()
            .id(landmark.id)
            .role(landmark.role)
            .aria_label((landmark.label)())
            .accessibility_id(landmark.id)
            .size_full()
            .flex()
            .children(content)
    }
}

/// The panes, made with the window's first frame.
#[derive(Clone)]
pub(super) struct Panes {
    pub rail: Entity<PaneView>,
    pub sidebar: Entity<PaneView>,
    pub list: Entity<PaneView>,
    pub reader: Entity<PaneView>,
}

impl Panes {
    pub fn new(cx: &mut Context<Mirador>) -> Self {
        let mirador = cx.entity();
        Self {
            rail: PaneView::new(&mirador, rail, RAIL, cx),
            sidebar: PaneView::new(&mirador, sidebar, SIDEBAR, cx),
            list: PaneView::new(&mirador, list, LIST, cx),
            reader: PaneView::new(&mirador, reader, READER, cx),
        }
    }
}

/// A pane, filling the element it is put in. That element gives it its place.
pub(super) fn embed(pane: &Entity<PaneView>) -> impl IntoElement {
    pane.clone().cached(StyleRefinement::default().size_full())
}

fn sidebar(mirador: &mut Mirador, window: &mut Window, cx: &mut Context<Mirador>) -> AnyElement {
    mirador.scroll_sidebar_at_edge(window, cx);
    let began = std::time::Instant::now();
    // Tinted with the colour of the Space shown (blended while Spaces are switched).
    let t = mirador.space_theme(mirador.theme());
    let floating = mirador.sidebar_floats();
    // While a swipe moves the Spaces' pages: the ones beside the Space shown.
    let pager = mirador.pager_frame(&t, cx);
    let sidebar = mirador.sidebar(&t, floating, pager, cx).into_any_element();
    mirador.space_frame(began.elapsed(), window, cx);
    sidebar
}

fn rail(mirador: &mut Mirador, _: &mut Window, cx: &mut Context<Mirador>) -> AnyElement {
    let t = mirador.space_theme(mirador.theme());
    mirador.rail(&t, cx).into_any_element()
}

fn list(mirador: &mut Mirador, window: &mut Window, cx: &mut Context<Mirador>) -> AnyElement {
    let t = mirador.theme();
    if mirador.in_empty_space() {
        return mirador.empty_space_pane(&t, true);
    }
    mirador.list(&t, window, cx).into_any_element()
}

/// Beside the list: what is picked, the open conversation, or the pane waiting for one.
fn reader(mirador: &mut Mirador, _: &mut Window, cx: &mut Context<Mirador>) -> AnyElement {
    let t = mirador.theme();
    if mirador.in_empty_space() {
        mirador.empty_space_pane(&t, false)
    } else if mirador.picked.len() >= 2 {
        mirador.bulk_pane(&t, cx).into_any_element()
    } else if mirador.reader_waits() {
        mirador.idle_pane(&t).into_any_element()
    } else {
        mirador.with_held(|mirador| mirador.reading(&t, cx).into_any_element())
    }
}

impl Mirador {
    /// Only the reading pane changed (where it is scrolled to): it alone is drawn again.
    /// Before the first frame there are no panes, and the window is.
    pub(super) fn notify_reader(&self, cx: &mut Context<Self>) {
        match &self.panes {
            Some(panes) => panes.reader.update(cx, |_, cx| cx.notify()),
            None => cx.notify(),
        }
    }

    /// The next frame for the reading pane alone, asked while the window draws. Asked as
    /// the window's (`Window::request_animation_frame`), every pane would be drawn again.
    pub(super) fn reader_frame(&self, window: &mut Window) {
        let Some(reader) = self.panes.as_ref().map(|panes| panes.reader.downgrade()) else {
            return window.request_animation_frame();
        };
        window.on_next_frame(move |_, cx| {
            reader.update(cx, |_, cx| cx.notify()).ok();
        });
    }

    /// Only the sidebar changed (where it is scrolled to): it alone is drawn again.
    pub(super) fn notify_sidebar(&self, cx: &mut Context<Self>) {
        match &self.panes {
            Some(panes) => panes.sidebar.update(cx, |_, cx| cx.notify()),
            None => cx.notify(),
        }
    }

    /// Only the slim sidebar changed (`wallpaper_windows`).
    #[cfg(target_os = "windows")]
    pub(super) fn notify_rail(&self, cx: &mut Context<Self>) {
        if let Some(panes) = &self.panes {
            panes.rail.update(cx, |_, cx| cx.notify());
        }
    }

    /// The next frame for the sidebar alone, as `reader_frame` is for the reading pane, and
    /// for the slim one, which has its colour (blended while Spaces are switched).
    pub(super) fn sidebar_frame(&self, window: &mut Window) {
        let Some(panes) = self.panes.as_ref() else {
            return window.request_animation_frame();
        };
        let both = [panes.sidebar.downgrade(), panes.rail.downgrade()];
        window.on_next_frame(move |_, cx| {
            for pane in &both {
                pane.update(cx, |_, cx| cx.notify()).ok();
            }
        });
    }
}
