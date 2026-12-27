//! A slider's track: a line filled up to a round thumb. A press on it puts the thumb there,
//! and the thumb then follows the pointer until it is let go, wherever in the window it
//! goes. Emails' text size (`text_size.rs`) has a stop for each size; Settings › Appearance ›
//! Sidebar opacity has none. What it means, its keys and what a screen reader is told are
//! its user's.

use super::*;

/// The thumb, and how far its centre stays from the line's ends.
const THUMB: f32 = 16.;
const INSET: f32 = 7.;

/// What a slider needs to keep between frames: where its track was drawn, and whether the
/// pointer is dragging its thumb.
#[derive(Clone, Default)]
pub(super) struct SliderState {
    track: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    dragging: std::rc::Rc<std::cell::Cell<bool>>,
}

impl SliderState {
    /// How far along the track `x` (window pixels) is, 0 to 1, from where it was drawn.
    fn along(&self, x: gpui::Pixels) -> Option<f32> {
        let track = self.track.get()?;
        let width = f32::from(track.size.width);
        (width > 0.).then(|| (f32::from(x - track.left()) / width).clamp(0., 1.))
    }
}

/// The track with its thumb `along` it (0 to 1) and a dot at each of `stops`. `pick` is told
/// where the pointer presses or drags.
pub(super) fn track<V: 'static>(
    t: &Theme,
    id: impl Into<gpui::ElementId>,
    along: f32,
    stops: &[f32],
    state: &SliderState,
    cx: &mut Context<V>,
    pick: impl Fn(&mut V, f32, &mut Context<V>) + Clone + 'static,
) -> Stateful<Div> {
    let dots = stops.iter().map(|&stop| {
        div()
            .absolute()
            .top(dp(7.5))
            .left(gpui::relative(stop))
            .ml(dp(-1.5))
            .size(dp(3.))
            .rounded_full()
            .bg(if stop <= along {
                t.text.opacity(0.55)
            } else {
                t.text3.opacity(0.8)
            })
    });
    let id = id.into();
    let selector = id.clone();
    let line = || div().absolute().top(dp(7.)).h(dp(4.));
    let (down, drawn, moving) = (state.clone(), state.clone(), state.clone());
    let me = cx.entity().downgrade();
    let drag = pick.clone();
    div()
        .id(id)
        .flex_1()
        .h(dp(18.))
        .px(dp(INSET))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                down.dragging.set(true);
                if let Some(along) = down.along(event.position.x) {
                    pick(this, along, cx);
                }
            }),
        )
        .child(
            div()
                .relative()
                .size_full()
                .debug_selector(move || selector.to_string())
                // Where the track is, for the pointer: its ends are the thumb's. A drag is
                // the window's, not the track's, so it goes on past the track's edges.
                .child(
                    gpui::canvas(
                        move |bounds, _, _| drawn.track.set(Some(bounds)),
                        move |_, _, window, _| {
                            let dragging = moving.dragging.clone();
                            window.on_mouse_event(
                                move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                                    if phase != gpui::DispatchPhase::Bubble
                                        || !moving.dragging.get()
                                    {
                                        return;
                                    }
                                    if event.pressed_button != Some(MouseButton::Left) {
                                        moving.dragging.set(false);
                                        return;
                                    }
                                    if let Some(along) = moving.along(event.position.x) {
                                        me.update(cx, |this, cx| drag(this, along, cx)).ok();
                                    }
                                },
                            );
                            window.on_mouse_event(move |_: &gpui::MouseUpEvent, _, _, _| {
                                dragging.set(false);
                            });
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(
                    line()
                        .left(dp(-INSET))
                        .right(dp(-INSET))
                        .rounded(dp(2.))
                        .bg(t.border_strong),
                )
                // Filled up to the thumb's centre: the line's end before the track's start,
                // then the part to the thumb.
                .child(
                    line()
                        .left(dp(-INSET))
                        .w(dp(INSET + 2.))
                        .rounded_l(dp(2.))
                        .bg(t.violet),
                )
                .child(line().left_0().w(gpui::relative(along)).bg(t.violet))
                .children(dots)
                .child(
                    div()
                        .absolute()
                        .top(dp(1.))
                        .left(gpui::relative(along))
                        .ml(dp(-THUMB / 2.))
                        .size(dp(THUMB))
                        .rounded_full()
                        .bg(t.text)
                        .shadow(vec![shadow(gpui::hsla(0., 0., 0., 0.35), 1., 3., 0.)]),
                ),
        )
}
