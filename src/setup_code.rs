//! A QR code on the screen that Mirador on a phone scans (`mirador_core::phone_setup`): the
//! accounts here go to the phone (`settings_phone`), or the phone's come here
//! (`add_account/phone.rs`).

use std::rc::Rc;

use super::*;
use gpui::Role;
use qrcodegen::{QrCode, QrCodeEcc};

/// The code's side, in points, with its white edge.
const CODE_SIDE: f32 = 232.;
/// The white edge a scanner needs round a code, in modules.
const QUIET: i32 = 4;

/// A QR code to draw: for each row, where its dark runs start and how long they are, in
/// modules.
pub(super) struct Drawn {
    size: i32,
    runs: Vec<(i32, i32, i32)>,
}

impl Drawn {
    pub(super) fn of(text: &str) -> Option<Self> {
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

/// The code of `drawn`, called `label` by a screen reader.
pub(super) fn shown_code(t: &Theme, label: SharedString, drawn: Rc<Drawn>) -> impl IntoElement {
    div()
        .id("phone-code")
        .debug_selector(|| "phone-code".into())
        .role(Role::Image)
        .aria_label(label)
        .flex_none()
        .size(dp(CODE_SIDE))
        .rounded(dp(12.))
        .bg(gpui::white())
        .border_1()
        .border_color(t.border)
        .child(code_view(drawn))
}

/// The code's place without a code: what is so instead.
pub(super) fn blank_code(t: &Theme, says: SharedString) -> AnyElement {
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

/// Whole seconds as minutes and seconds: 1:43.
pub(super) fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
