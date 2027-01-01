//! The SwiftUI app's design for Rune. Values come from native/swift's Kit.swift, through
//! docs/looks.md, and from macOS for the standard controls that SwiftUI brings along.
#![allow(dead_code, unused_imports)]
use super::*;
use rune::{Tx, row};
use rune_headless as head;

pub mod alert;
pub mod badge;
pub mod bar;
pub mod button;
pub mod disclosure;
pub mod divider;
pub mod form;
pub mod group_box;
pub mod key_cap;
pub mod list;
pub mod marked;
pub mod menu;
pub mod picker;
pub mod placeholder;
pub mod popover;
pub mod progress;
pub mod sheet;
pub mod slider;
pub mod stepper;
pub mod tab_view;
pub mod table;
pub mod text_field;
pub mod tile;
pub mod toggle;
pub mod unavailable;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub window: Color,
    pub primary: Color,
    pub secondary: Color,
    pub tertiary: Color,
    pub quiet: Color,
    pub line: Color,
    pub hover: Color,
    pub picked: Color,
    pub control: Color,
    pub pressed: Color,
    pub mark: Color,
    pub green: Color,
    pub orange: Color,
    pub red: Color,
    pub accent: Color,
}
impl Theme {
    /// `accent` is the person's own, from `Cx::accent`.
    pub fn new(dark: bool, accent: Color) -> Self {
        let ink = if dark { Color::WHITE } else { Color::BLACK };
        // Opacities of primary, which is itself 85% opaque.
        let of = |a: f32| ink.alpha(0.85 * a);
        let pick = |light, night| rgb(if dark { night } else { light });
        Self {
            dark,
            window: pick(0xf6f6f6, 0x282828),
            primary: of(1.),
            secondary: ink.alpha(if dark { 0.55 } else { 0.5 }),
            tertiary: ink.alpha(if dark { 0.25 } else { 0.26 }),
            quiet: of(0.68),
            line: ink.alpha(0.1),
            hover: of(0.05),
            picked: of(0.1),
            control: of(0.09),
            pressed: of(0.16),
            mark: pick(0xffcc00, 0xffd60a).alpha(0.3),
            green: pick(0x34c759, 0x30d158),
            orange: pick(0xff9500, 0xff9f0a),
            red: pick(0xff3b30, 0xff453a),
            accent,
        }
    }
}
pub mod radius {
    pub const ROW: f32 = 10.;
    pub const BUTTON: f32 = 7.;
    pub const TILE: f32 = 6.5;
    pub const KEY: f32 = 5.;
}
pub const SEARCH: TextStyle = font(18., 22., 400.);
pub const TITLE: TextStyle = font(13.5, 17., 500.);
pub const DETAIL: TextStyle = font(11.5, 14., 400.);
pub const HEADING: TextStyle = font(11., 14., 600.);
pub const FOOTER: TextStyle = font(12., 15., 500.);
/// Fast and without bounce. Selection and new results do not animate at all.
pub const FADE: Curve = bezier(0.16, 0.23, 1., 0.32, 1.);

/// All corners are continuous, like macOS draws them.
pub fn soft(e: El, radius: f32) -> El {
    e.radius(radius).continuous_corners()
}
/// Clear, lit under the pointer, darker at once while pressed.
pub fn quiet_button(e: El, t: &Theme) -> El {
    soft(e, radius::BUTTON)
        .fill(t.control.alpha(0.))
        .hover_fill(t.control)
        .press_fill(t.pressed)
        .hover_motion(FADE, FADE)
        .press_motion(Curve::Instant, Curve::Instant)
}
/// A button with only an icon, 30 by 28. Its name shows as a tooltip.
pub fn icon_button<S: 'static>(
    key: impl Into<String>,
    face: El,
    name: &str,
    t: &Theme,
    press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let e = quiet_button(row().center().w(30.).h(28.).child(face), t);
    head::Button::new(e).label(name).on_press(press).build().key(key.into()).help(name)
}
