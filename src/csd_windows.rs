//! The window's frame on Windows (see `csd`): no title bar above the app, as on a Mac. The
//! app's own top bar is what the window is moved by, and minimize, maximize and close sit
//! at its right end, as high as the bar, where Windows has them. Windows still draws the
//! border, the shadow and the rounded corners, and resizes the window by its edges.
//!
//! What the buttons and the bar do is asked of Windows as its own title bar would (a
//! `WM_SYSCOMMAND`), posted rather than sent: moving a window runs a message loop of its
//! own until the button is let go, which must not start while the app is being drawn.
//! Windows knows where the maximize button is (`WindowControlArea::Max`), so holding the
//! pointer on it shows the snap layouts.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Div, InteractiveElement, IntoElement, ParentElement, Pixels, Point, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, WindowControlArea, div,
};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, HTCAPTION, PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE,
    SC_MOVE, SC_RESTORE, WM_SYSCOMMAND, WS_MAXIMIZEBOX,
};

use crate::a11y::Accessible as _;
use crate::popup::hwnd;
use crate::theme::Theme;
use crate::ui::{OwnPress, dp, icon, zoom};

/// A button's width, as Windows' own (screen points: they don't grow with the interface).
const BUTTON: f32 = 46.;
/// The buttons' glyphs (screen points).
const GLYPH: f32 = 14.;
/// The room kept clear before the buttons (design points).
const CLEAR: f32 = 10.;
/// How high the buttons are in a window with no top bar of its own (`strip`), as Windows'.
const STRIP: f32 = 32.;
/// The close button under the pointer, in Windows' red.
const CLOSE_RED: u32 = 0xc42b1c;

/// Undocumented but old: shows the window's system menu (Restore, Move, Size…) at a point of
/// the screen, as a right click on a title bar does.
const WM_POPUPSYSTEMMENU: u32 = 0x0313;

/// The room the three buttons take at the top bar's right end (design points).
pub fn reserve() -> f32 {
    3. * BUTTON / zoom() + CLEAR
}

/// The height kept free over what scrolls in a window with no top bar of its own
/// (Settings), for its buttons (design points).
pub fn strip() -> f32 {
    STRIP / zoom()
}

fn post(window: &Window, message: u32, wparam: usize, lparam: isize) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    // SAFETY: the window's own handle; a posted message carries no pointers.
    if let Err(error) = unsafe { PostMessageW(Some(hwnd), message, WPARAM(wparam), LPARAM(lparam)) }
    {
        eprintln!("mirador: the window did not take a command ({error})");
    }
}

fn command(window: &Window, command: u32) {
    post(window, WM_SYSCOMMAND, command as usize, 0);
}

/// Whether the window can be maximized: not one of a fixed size (the shortcuts).
fn can_maximize(window: &Window) -> bool {
    hwnd(window).is_some_and(|hwnd: HWND| {
        // SAFETY: a plain query of the window's own handle.
        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
        style as u32 & WS_MAXIMIZEBOX.0 != 0
    })
}

/// Has Windows move the window with the pointer, whose button is down, until it is let go:
/// to an edge or the top of the screen to snap it, too.
pub fn start_move(window: &Window) {
    let_go();
    command(window, SC_MOVE | HTCAPTION);
}

/// Gives up the pointer, which GPUI holds on to from a press until the button is let go:
/// Windows takes no command for a window that has it.
fn let_go() {
    // SAFETY: only ends this thread's own hold, if it has one.
    let _ = unsafe { ReleaseCapture() };
}

/// Maximizes the window, or puts it back. At the second press of a double click too.
pub fn toggle_maximized(window: &Window) {
    let_go();
    if window.is_maximized() {
        command(window, SC_RESTORE);
    } else if can_maximize(window) {
        command(window, SC_MAXIMIZE);
    }
}

/// The window's system menu at `at` in it.
pub fn show_menu(window: &Window, at: Point<Pixels>) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let scale = window.scale_factor();
    let mut point = POINT {
        x: (f32::from(at.x) * scale) as i32,
        y: (f32::from(at.y) * scale) as i32,
    };
    // SAFETY: the window's own handle and a point that lives through the call.
    if unsafe { ClientToScreen(hwnd, &mut point) }.as_bool() {
        let packed = (point.y as u16 as u32) << 16 | point.x as u16 as u32;
        post(window, WM_POPUPSYSTEMMENU, 0, packed as i32 as isize);
    }
}

/// Minimize, maximize (or restore) and close at the window's top right corner: as high as
/// the app's top bar, or in a window with none (`band`) as Windows' own. Close asks the
/// window as Windows' close button does, so it does what it did there.
pub fn buttons(window: &Window, t: &Theme, band: bool) -> AnyElement {
    // Over the bar's bottom line, which goes on under them.
    let height = if band { STRIP } else { crate::ui::TOP_BAR - 1. };
    let (glyph, name) = if window.is_maximized() {
        ("copy", t!("menu-window-button-restore"))
    } else {
        ("square", t!("menu-window-button-maximize"))
    };
    div()
        .absolute()
        .top_0()
        .right_0()
        .h(dp(height / zoom()))
        .flex()
        .child(
            button(
                t,
                "window-minimize",
                "minus",
                t!("menu-window-button-minimize"),
            )
            .window_control_area(WindowControlArea::Min)
            .on_click(|_, window, _| command(window, SC_MINIMIZE)),
        )
        .when(can_maximize(window), |d| {
            d.child(
                button(t, "window-maximize", glyph, name)
                    .window_control_area(WindowControlArea::Max)
                    .on_click(|_, window, _| toggle_maximized(window)),
            )
        })
        .child(
            button(t, "window-close", "x", t!("menu-window-close-window"))
                .window_control_area(WindowControlArea::Close)
                .on_click(|_, window, _| command(window, SC_CLOSE)),
        )
        .into_any_element()
}

fn button(t: &Theme, id: &'static str, glyph: &str, name: SharedString) -> Stateful<Div> {
    let closes = id == "window-close";
    let hover = if closes {
        gpui::rgb(CLOSE_RED).into()
    } else {
        t.hover
    };
    let glyph = icon(glyph, GLYPH / zoom(), t.text2);
    div()
        .id(id)
        .group(id)
        .flex()
        .items_center()
        .justify_center()
        .w(dp(BUTTON / zoom()))
        .h_full()
        // What is under the button never sees the pointer through it.
        .occlude()
        .hover(move |s| s.bg(hover))
        .a11y_button(name)
        .own_press()
        .child(if closes {
            glyph.group_hover(id, |s| s.text_color(gpui::white()))
        } else {
            glyph
        })
}
