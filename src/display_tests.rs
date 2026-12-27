//! Settings › Appearance and the system's display settings (`display_prefs.rs`): every
//! interface size on offer, the system's text size followed or not, the contrast, Sidebar
//! transparency with its style and opacity, Sidebar icons; and at 200% on a small screen, what still fits the window.

use super::*;
use crate::app::a11y_tests::{A11yNode, A11yTree, press, redraw, screen_reader_on};
use crate::app::app_tests::{launched_with, server_with};
use crate::display_prefs::{Contrast, DisplayPrefs};
use gpui::{VisualTestContext, WindowHandle};

fn open_appearance(
    nimbra: &Entity<Nimbra>,
    cx: &mut VisualTestContext,
) -> (WindowHandle<SettingsWindow>, VisualTestContext) {
    cx.simulate_keystrokes("secondary-,");
    cx.run_until_parked();
    let settings = nimbra
        .read_with(cx, |nimbra, _| nimbra.settings_window)
        .expect("the Settings window opens");
    let mut scx = VisualTestContext::from_window(settings.into(), &cx.cx);
    screen_reader_on(&mut scx);
    settings
        .update(&mut scx, |s, _, cx| s.show(Tab::Appearance, None, cx))
        .expect("the Settings window is open");
    redraw(&mut scx);
    (settings, scx)
}

#[test]
fn every_interface_size_up_to_200_is_offered_and_picked_as_saved() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (_settings, mut scx) = open_appearance(&nimbra, cx);
    let tree = A11yTree::of(&mut scx);
    let group = tree.expect("RadioGroup", &t!("settings-interface-size"));
    let options = tree.children(&group);
    let labels: Vec<_> = options.iter().filter_map(|o| o.label()).collect();
    assert_eq!(
        labels,
        ["90%", "100%", "110%", "125%", "150%", "175%", "200%"],
        "{}",
        tree.dump()
    );
    // 200% is picked and kept as picked, though the engine's own steps stop at 175%.
    let biggest = options.last().unwrap().clone();
    press(&mut scx, &biggest);
    redraw(&mut scx);
    assert_eq!(nimbra.read_with(cx, |n, _| n.settings.interface_zoom), 200);
    // At 200% the sizes no longer fit side by side: a pop-up list, the size its value.
    let tree = A11yTree::of(&mut scx);
    let list = tree.expect("ComboBox", &t!("settings-interface-size"));
    assert_eq!(list.value(), Some("200%"), "{}", tree.dump());
    // Back to its own size, so the other tests' windows are drawn as theirs.
    nimbra.update(cx, |n, cx| n.set_interface_zoom(100, cx));
    assert_eq!(crate::ui::zoom(), 1.);
}

#[test]
fn the_systems_text_size_and_contrast_are_followed_unless_chosen_otherwise() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (_settings, mut scx) = open_appearance(&nimbra, cx);
    assert_eq!(crate::display_prefs::current(), DisplayPrefs::default());
    let tree = A11yTree::of(&mut scx);

    // A Mac has no system text size to follow: no switch there.
    if cfg!(target_os = "macos") {
        assert!(
            tree.find("Switch", &t!("settings-follow-text-size"))
                .is_none()
        );
    } else {
        let follow = tree.expect("Switch", &t!("settings-follow-text-size"));
        // Off unless turned on.
        assert_eq!(follow.toggled(), Some("False"));
        assert_eq!(
            follow.description(),
            Some(t!("settings-follow-text-size-detail").as_ref())
        );
        press(&mut scx, &follow);
        redraw(&mut scx);
        assert!(crate::display_prefs::current().follow_text_size);
        let tree = A11yTree::of(&mut scx);
        assert_eq!(
            tree.expect("Switch", &t!("settings-follow-text-size"))
                .toggled(),
            Some("True")
        );
    }

    // Contrast: System, or Increased whatever the system says.
    let tree = A11yTree::of(&mut scx);
    let contrast = tree.expect("RadioGroup", &t!("settings-contrast"));
    let options = tree.children(&contrast);
    let labels: Vec<_> = options.iter().filter_map(|o| o.label()).collect();
    assert_eq!(
        labels,
        [
            t!("settings-contrast-system").as_ref(),
            t!("settings-contrast-increased").as_ref()
        ]
    );
    assert_eq!(options[0].toggled(), Some("True"));
    assert!(!crate::display_prefs::increased_contrast());
    press(&mut scx, &options[1]);
    redraw(&mut scx);
    assert_eq!(
        crate::display_prefs::current().contrast,
        Contrast::Increased
    );
    assert!(crate::display_prefs::increased_contrast());
    assert!(crate::display_prefs::opaque_sidebar());
    crate::display_prefs::set(DisplayPrefs::default());
}

#[test]
fn sidebar_transparency_off_shows_the_themes_own_colour_and_on_the_desktop_again() {
    use crate::theme::{Colors, Theme, c, preset_hexes};
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let sidebar = || Theme::of_colors(Colors::Nimbra, true).sidebar;
    let (_settings, mut scx) = open_appearance(&nimbra, cx);

    // On unless turned off: the desktop shows through, as before there was the switch.
    let tree = A11yTree::of(&mut scx);
    let switch = tree.expect("Switch", &t!("settings-sidebar-transparency"));
    assert_eq!(switch.toggled(), Some("True"));
    assert_eq!(
        switch.description(),
        Some(t!("settings-sidebar-transparency-detail").as_ref())
    );
    assert!(!crate::display_prefs::opaque_sidebar());
    let see_through = sidebar();
    // Windows draws the desktop picture over a solid colour (`wallpaper_windows`).
    assert_eq!(see_through.a < 1., !cfg!(target_os = "windows"));
    assert_eq!(crate::ui::sidebar_blur(), 40);

    // Off: the theme's colour and nothing under it, at the normal contrast.
    press(&mut scx, &switch);
    redraw(&mut scx);
    assert!(!crate::display_prefs::current().sidebar_transparency);
    assert!(crate::display_prefs::opaque_sidebar());
    assert!(!crate::display_prefs::increased_contrast());
    assert_eq!(sidebar(), c(preset_hexes(Colors::Nimbra, true)[2], 1.));
    assert_eq!(crate::ui::sidebar_blur(), 0);
    if cfg!(target_os = "linux") {
        assert_eq!(
            crate::ui::main_window_background(),
            gpui::WindowBackgroundAppearance::Opaque
        );
    }
    let switch = A11yTree::of(&mut scx).expect("Switch", &t!("settings-sidebar-transparency"));
    assert_eq!(switch.toggled(), Some("False"));

    // On again: as it was.
    press(&mut scx, &switch);
    redraw(&mut scx);
    assert_eq!(crate::display_prefs::current(), DisplayPrefs::default());
    assert_eq!(sidebar(), see_through);

    // On never overrides the accessibility settings.
    crate::integration::set_display_options_for_tests(crate::integration::DisplayOptions {
        reduce_transparency: true,
        ..Default::default()
    });
    assert!(crate::display_prefs::opaque_sidebar());
    crate::integration::set_display_options_for_tests(Default::default());
    crate::display_prefs::set(DisplayPrefs {
        contrast: Contrast::Increased,
        ..DisplayPrefs::default()
    });
    assert!(crate::display_prefs::opaque_sidebar());
    crate::display_prefs::set(DisplayPrefs::default());
}

#[test]
fn a_see_through_sidebar_is_frosted_or_clear() {
    use crate::display_prefs::SidebarStyle;
    use gpui::WindowBackgroundAppearance::{Blurred, Transparent};
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (_settings, mut scx) = open_appearance(&nimbra, cx);
    let title = t!("settings-sidebar-style");
    let tree = A11yTree::of(&mut scx);
    // Windows' window is opaque, so there is nothing to choose.
    if cfg!(target_os = "windows") {
        assert!(tree.find("RadioGroup", &title).is_none());
        return;
    }
    let options = |scx: &mut VisualTestContext| {
        let tree = A11yTree::of(scx);
        tree.children(&tree.expect("RadioGroup", &title))
    };
    let shown = options(&mut scx);
    let labels: Vec<_> = shown.iter().filter_map(|o| o.label()).collect();
    assert_eq!(
        labels,
        [
            t!("settings-sidebar-style-frosted").as_ref(),
            t!("settings-sidebar-style-clear").as_ref()
        ]
    );
    // Frosted unless chosen.
    assert_eq!(shown[0].toggled(), Some("True"));
    assert_eq!(crate::ui::main_window_background(), Blurred);
    // Clear: nothing is blurred, and the sidebar as opaque as it was.
    press(&mut scx, &shown[1]);
    redraw(&mut scx);
    assert_eq!(options(&mut scx)[1].toggled(), Some("True"));
    assert_eq!(
        crate::display_prefs::current(),
        DisplayPrefs {
            sidebar_style: SidebarStyle::Clear,
            ..DisplayPrefs::default()
        }
    );
    assert_eq!(crate::ui::main_window_background(), Transparent);
    assert_eq!(crate::ui::sidebar_blur(), 0);
    assert_eq!(crate::display_prefs::sidebar_opacity(), 0.88);
    // Transparency off takes the choice and the opacity away, and on brings both back.
    let switch = |scx: &mut VisualTestContext| {
        let switch = A11yTree::of(scx).expect("Switch", &t!("settings-sidebar-transparency"));
        press(scx, &switch);
        redraw(scx);
    };
    switch(&mut scx);
    let tree = A11yTree::of(&mut scx);
    assert!(tree.find("RadioGroup", &title).is_none());
    let opacity = t!("settings-sidebar-opacity");
    assert!(tree.find("Slider", &opacity).is_none());
    assert_ne!(crate::ui::main_window_background(), Transparent);
    switch(&mut scx);
    assert_eq!(options(&mut scx)[1].toggled(), Some("True"));
    assert!(A11yTree::of(&mut scx).find("Slider", &opacity).is_some());
    let shown = options(&mut scx);
    press(&mut scx, &shown[0]);
    assert_eq!(crate::display_prefs::current(), DisplayPrefs::default());
    assert_eq!(crate::ui::main_window_background(), Blurred);
}

#[test]
fn the_sidebars_opacity_is_dragged_stepped_with_the_keys_and_told_to_a_screen_reader() {
    use crate::app::a11y_tests::a11y_action;
    use crate::theme::{Colors, Theme, c, preset_hexes};
    use gpui::{AccessibleAction, Modifiers, MouseButton, point, px};
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (settings, mut scx) = open_appearance(&nimbra, cx);
    let opacity = || crate::display_prefs::current().sidebar_opacity;
    let slider = |scx: &mut VisualTestContext| {
        redraw(scx);
        A11yTree::of(scx).expect("Slider", &t!("settings-sidebar-opacity"))
    };
    let shown = slider(&mut scx);
    assert_eq!(shown.numeric_value(), Some(88.));
    assert_eq!(shown.value(), Some("88%"));

    // The keys and a screen reader go by fives, on fives.
    a11y_action(&mut scx, &shown, AccessibleAction::Increment);
    assert_eq!(opacity(), 90);
    let shown = slider(&mut scx);
    assert_eq!(shown.value(), Some("90%"));
    a11y_action(&mut scx, &shown, AccessibleAction::Decrement);
    assert_eq!(opacity(), 85);
    settings
        .update(&mut scx, |s, window, cx| {
            let focus = s.stops.handle("sidebar-opacity", cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    redraw(&mut scx);
    scx.simulate_keystrokes("left left");
    assert_eq!(opacity(), 75);
    scx.simulate_keystrokes("right");
    assert_eq!(opacity(), 80);

    // The pointer takes any percent. In a window tall enough to show it.
    scx.simulate_resize(gpui::size(px(900.), px(3000.)));
    redraw(&mut scx);
    let track = scx
        .debug_bounds("sidebar-opacity-track")
        .expect("the opacity's track is drawn");
    let y = track.center().y;
    let at = |share: f32| point(track.left() + track.size.width * share, y);
    let (left, none) = (MouseButton::Left, Modifiers::none());
    scx.simulate_mouse_down(at(0.5), left, none);
    assert_eq!(opacity(), 55);
    scx.simulate_mouse_move(at(0.3), left, none);
    assert_eq!(opacity(), 37);
    // The sidebar follows while it is dragged, in the theme's own colour.
    let sidebar = Theme::of_colors(Colors::Nimbra, true).sidebar;
    let own = preset_hexes(Colors::Nimbra, true)[2];
    if cfg!(target_os = "windows") {
        assert_eq!(sidebar, c(own, 1.));
    } else {
        assert_eq!(sidebar, c(own, 0.37));
    }
    // Off the track the drag goes on, and past its ends stops at them.
    scx.simulate_mouse_move(at(0.4) + point(px(0.), px(90.)), left, none);
    assert_eq!(opacity(), 46);
    scx.simulate_mouse_move(at(-2.), left, none);
    assert_eq!(opacity(), *crate::display_prefs::OPACITY.start());
    scx.simulate_mouse_move(at(3.), left, none);
    assert_eq!(opacity(), 100);
    // Whole, the sidebar is as with transparency off.
    assert!(crate::display_prefs::opaque_sidebar());
    let solid = Theme::of_colors(Colors::Nimbra, true).sidebar;
    assert_eq!(solid, c(own, 1.));
    assert_eq!(crate::ui::sidebar_blur(), 0);
    // Let go, it no longer follows.
    scx.simulate_mouse_up(at(3.), left, none);
    scx.simulate_mouse_move(at(0.5), None, none);
    scx.simulate_mouse_move(at(0.5), left, none);
    assert_eq!(opacity(), 100);
    crate::display_prefs::set(DisplayPrefs::default());
}

#[test]
fn sidebar_icons_are_a_choice_in_every_theme_and_customs_stay_its_own() {
    use crate::display_prefs::SidebarIcons;
    use crate::theme::Colors;
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    let (_settings, mut scx) = open_appearance(&nimbra, cx);
    let show = |scx: &mut VisualTestContext, colors| {
        nimbra.update(scx, |n, cx| n.set_theme_colors(colors, cx));
        redraw(scx);
    };
    // The row's two options, and whether One color is the one picked.
    let row = |scx: &mut VisualTestContext| {
        let tree = A11yTree::of(scx);
        let group = tree.expect("RadioGroup", &t!("settings-custom-icons"));
        let options = tree.children(&group);
        let labels: Vec<_> = options.iter().filter_map(|o| o.label()).collect();
        let (color, plain) = (
            t!("settings-custom-icons-color"),
            t!("settings-custom-icons-plain"),
        );
        assert_eq!(labels, [color.as_ref(), plain.as_ref()], "{}", tree.dump());
        let picked = options[1].toggled() == Some("True");
        assert_eq!(options[0].toggled() == Some("True"), !picked);
        (options, picked)
    };
    let pick = |scx: &mut VisualTestContext, at: usize| {
        let options = row(scx).0;
        press(scx, &options[at]);
        redraw(scx);
        assert_eq!(row(scx).1, at == 1);
    };
    let chosen = || crate::display_prefs::current().sidebar_icons;
    let presets = || Colors::ALL.into_iter().filter(|c| *c != Colors::Custom);

    // There whatever the colours, saying what they show: only Mono comes in one.
    for colors in presets() {
        show(&mut scx, colors);
        assert_eq!(row(&mut scx).1, colors == Colors::Mono, "{colors:?}");
    }

    // One color holds in every preset, and leaves the rest of Appearance alone.
    show(&mut scx, Colors::Nord);
    pick(&mut scx, 1);
    assert_eq!(
        crate::display_prefs::current(),
        DisplayPrefs {
            sidebar_icons: SidebarIcons::OneColor,
            ..DisplayPrefs::default()
        }
    );
    for colors in presets() {
        show(&mut scx, colors);
        assert!(row(&mut scx).1, "{colors:?}");
    }

    // Back to Multicolor: Mono is as it comes again, and picking what it shows is no change.
    show(&mut scx, Colors::Gruvbox);
    pick(&mut scx, 0);
    assert_eq!(chosen(), SidebarIcons::Theme);
    show(&mut scx, Colors::Mono);
    pick(&mut scx, 1);
    assert_eq!(chosen(), SidebarIcons::Theme);
    // Mono takes colours once asked to, and gives them up again.
    pick(&mut scx, 0);
    assert_eq!(chosen(), SidebarIcons::Multicolor);
    pick(&mut scx, 1);
    assert_eq!(chosen(), SidebarIcons::Theme);

    // Custom, the first time, starts from what was shown, then keeps its own for each side.
    show(&mut scx, Colors::Nord);
    pick(&mut scx, 1);
    assert!(nimbra.read_with(&scx, |n, _| n.settings.custom_colors.is_none()));
    show(&mut scx, Colors::Custom);
    assert!(row(&mut scx).1);
    let sides = |scx: &mut VisualTestContext| {
        nimbra.read_with(scx, |n, _| {
            let custom = n.settings.custom_colors.as_ref().unwrap();
            let sides = [&custom.light, &custom.dark].map(|side| side.sidebar_icons_plain);
            (sides[0], sides[1])
        })
    };
    assert_eq!(sides(&mut scx), (true, true));
    let editing = |scx: &mut VisualTestContext, at: usize| {
        let tree = A11yTree::of(scx);
        let group = tree.expect("RadioGroup", &t!("settings-custom-editing"));
        press(scx, &tree.children(&group)[at]);
        redraw(scx);
    };
    editing(&mut scx, 0);
    pick(&mut scx, 0);
    assert_eq!(sides(&mut scx), (false, true));
    editing(&mut scx, 1);
    assert!(row(&mut scx).1);
    pick(&mut scx, 0);
    pick(&mut scx, 1);
    assert_eq!(sides(&mut scx), (false, true));
    // The presets' choice was not touched by Custom's, nor Custom's by theirs.
    assert_eq!(chosen(), SidebarIcons::OneColor);
    show(&mut scx, Colors::Nimbra);
    assert!(row(&mut scx).1);
    pick(&mut scx, 0);
    show(&mut scx, Colors::Custom);
    assert_eq!(sides(&mut scx), (false, true));

    show(&mut scx, Colors::Nimbra);
    crate::display_prefs::set(DisplayPrefs::default());
}

#[test]
fn the_systems_text_size_scales_every_window_while_it_is_followed() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    // Windows' Text size at 150%, or GNOME's Large Text and more: told by the system.
    crate::integration::set_display_options_for_tests(crate::integration::DisplayOptions {
        text_scale: 150,
        ..Default::default()
    });
    nimbra.update(cx, |n, cx| n.display_options_changed(cx));
    // Not followed out of the box: the interface size alone.
    assert_eq!(crate::ui::zoom(), 1.);
    let followed = DisplayPrefs {
        follow_text_size: true,
        ..DisplayPrefs::default()
    };
    nimbra.update(cx, |n, cx| n.set_display_prefs(followed, cx));
    assert_eq!(crate::ui::zoom(), 1.5);
    nimbra.update(cx, |n, cx| n.set_display_prefs(DisplayPrefs::default(), cx));
    assert_eq!(crate::ui::zoom(), 1.);
    nimbra.update(cx, |n, cx| n.set_display_prefs(followed, cx));
    crate::integration::set_display_options_for_tests(Default::default());
    nimbra.update(cx, |n, cx| n.display_options_changed(cx));
    assert_eq!(crate::ui::zoom(), 1.);
}

/// What is cut off at a window's sides at 200% on a small screen (below the bottom is only
/// scrolled away: the panes and Settings scroll). Run alone (it draws every window
/// at 200%, which other tests running beside it would see):
/// `cargo test probe_200 -- --ignored --nocapture --test-threads=1`.
#[test]
fn a_change_in_the_systems_display_settings_reaches_the_running_app() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[server_with("me@work.example", "w1")]);
    // As the app runs: its window is the main window, which a change updates.
    let handle = cx.update(|window, _| window.window_handle());
    crate::MAIN_WINDOW.with(|main| main.set(Some(handle)));
    // Follow the system's text size turned on.
    crate::display_prefs::set(DisplayPrefs {
        follow_text_size: true,
        ..DisplayPrefs::default()
    });
    crate::integration::set_display_options_for_tests(crate::integration::DisplayOptions {
        text_scale: 125,
        reduce_transparency: true,
        ..Default::default()
    });
    // The event as the system's watcher hands it to the app (`watch_system`), from inside
    // the app's own update.
    nimbra.update(cx, |n, cx| {
        n.on_system_event(crate::integration::Event::DisplayOptions, cx)
    });
    cx.run_until_parked();
    assert_eq!(crate::ui::zoom(), 1.25);
    assert!(crate::display_prefs::opaque_sidebar());
    // Through Settings too (Follow the system's text size off), the same way.
    nimbra.update(cx, |n, cx| {
        n.set_display_prefs(
            DisplayPrefs {
                follow_text_size: false,
                ..DisplayPrefs::default()
            },
            cx,
        )
    });
    cx.run_until_parked();
    assert_eq!(crate::ui::zoom(), 1.);
    crate::integration::set_display_options_for_tests(Default::default());
    crate::display_prefs::set(DisplayPrefs::default());
    crate::MAIN_WINDOW.with(|main| main.set(None));
}

/// The nodes of `cx`'s window that reach past its left or right side.
fn cut_at_the_sides(cx: &mut VisualTestContext) -> Vec<String> {
    let (size, scale) = cx.update(|window, _| (window.viewport_size(), window.scale_factor()));
    let width = f64::from(f32::from(size.width) * scale);
    A11yTree::of(cx)
        .all()
        .into_iter()
        .filter(|n: &A11yNode| {
            n.bounds()
                .is_some_and(|[x0, _, x1, _]| x0 < -0.5 || x1 > width + 0.5)
        })
        .map(|n| format!("{} {:?} {:?}", n.role(), n.label(), n.bounds()))
        .collect()
}

#[test]
#[ignore]
fn probe_200_percent_on_small_screens() {
    for (width, height) in [(1366., 728.), (1920., 1032.)] {
        let mut app = gpui::TestAppContext::single();
        let (_one, _, nimbra, cx) =
            launched_with(&mut app, &[server_with("me@work.example", "w1")]);
        nimbra.update(cx, |n, cx| n.set_interface_zoom(200, cx));
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(height)));
        screen_reader_on(cx);
        let cut = cut_at_the_sides(cx);
        println!(
            "main window {width}x{height} at 200%: {} cut: {cut:#?}",
            cut.len()
        );
        let (_settings, mut scx) = open_appearance(&nimbra, cx);
        scx.simulate_resize(gpui::size(gpui::px(width.min(1440.)), gpui::px(height)));
        redraw(&mut scx);
        let cut = cut_at_the_sides(&mut scx);
        println!(
            "settings {width}x{height} at 200%: {} cut: {cut:#?}",
            cut.len()
        );
        nimbra.update(cx, |n, cx| n.set_interface_zoom(100, cx));
    }
}
