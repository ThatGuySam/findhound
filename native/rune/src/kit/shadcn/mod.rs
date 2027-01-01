//! shadcn/ui for Rune: New York v4 with the neutral theme, at commit 00d00f6a.
//! MIT License, Copyright (c) 2023 shadcn. Values come from its source, through docs/looks.md.
//!
//! Every component is a builder. `build(t)` returns the element. Components that open
//! something also take `layer`, the elements that the window draws on top.
#![allow(dead_code, unused_imports)]
use super::*;
use rune::{Align, Cx, Side, Transition, Vec2};

pub mod accordion;
pub mod alert;
pub mod alert_dialog;
pub mod aspect_ratio;
pub mod attachment;
pub mod avatar;
pub mod badge;
pub mod breadcrumb;
pub mod bubble;
pub mod button;
pub mod button_group;
pub mod calendar;
pub mod card;
pub mod carousel;
pub mod chart;
pub mod checkbox;
pub mod code_block;
pub mod collapsible;
pub mod combobox;
pub mod command;
pub mod context_menu;
pub mod dialog;
pub mod direction;
pub mod drawer;
pub mod dropdown_menu;
pub mod empty;
pub mod field;
pub mod form;
pub mod hover_card;
pub mod input;
pub mod input_group;
pub mod input_otp;
pub mod item;
pub mod kbd;
pub mod label;
pub mod marker;
pub mod menu;
pub mod menubar;
pub mod message;
pub mod message_scroller;
pub mod native_select;
pub mod navigation_menu;
pub mod pagination;
pub mod popover;
pub mod progress;
pub mod questionnaire;
pub mod radio_group;
pub mod resizable;
pub mod scroll_area;
pub mod select;
pub mod separator;
pub mod sheet;
pub mod sidebar;
pub mod skeleton;
pub mod slider;
pub mod sonner;
pub mod spinner;
pub mod switch;
pub mod table;
pub mod tabs;
pub mod textarea;
pub mod toast;
pub mod toggle;
pub mod toggle_group;
pub mod tooltip;
pub mod trace;

/// The theme tokens. Pass it to every `build`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub background: Color,
    pub foreground: Color,
    pub card: Color,
    pub card_foreground: Color,
    pub popover: Color,
    pub popover_foreground: Color,
    pub primary: Color,
    pub primary_foreground: Color,
    pub secondary: Color,
    pub secondary_foreground: Color,
    pub muted: Color,
    pub muted_foreground: Color,
    pub accent: Color,
    pub accent_foreground: Color,
    pub destructive: Color,
    pub border: Color,
    pub input: Color,
    pub ring: Color,
    pub chart: [Color; 5],
    pub sidebar: Color,
    pub sidebar_foreground: Color,
    pub sidebar_primary: Color,
    pub sidebar_primary_foreground: Color,
    pub sidebar_accent: Color,
    pub sidebar_accent_foreground: Color,
    pub sidebar_border: Color,
    pub sidebar_ring: Color,
}
fn light() -> Theme {
    Theme {
        dark: false,
        background: rgb(0xffffff),
        foreground: rgb(0x0a0a0a),
        card: rgb(0xffffff),
        card_foreground: rgb(0x0a0a0a),
        popover: rgb(0xffffff),
        popover_foreground: rgb(0x0a0a0a),
        primary: rgb(0x171717),
        primary_foreground: rgb(0xfafafa),
        secondary: rgb(0xf5f5f5),
        secondary_foreground: rgb(0x171717),
        muted: rgb(0xf5f5f5),
        muted_foreground: rgb(0x737373),
        accent: rgb(0xf5f5f5),
        accent_foreground: rgb(0x171717),
        destructive: rgb(0xe7000b),
        border: rgb(0xe5e5e5),
        input: rgb(0xe5e5e5),
        ring: rgb(0xa1a1a1),
        sidebar: rgb(0xfafafa),
        sidebar_foreground: rgb(0x0a0a0a),
        sidebar_primary: rgb(0x171717),
        sidebar_primary_foreground: rgb(0xfafafa),
        sidebar_accent: rgb(0xf5f5f5),
        sidebar_accent_foreground: rgb(0x171717),
        sidebar_border: rgb(0xe5e5e5),
        sidebar_ring: rgb(0xa1a1a1),
        chart: [rgb(0xd4d4d4), rgb(0x737373), rgb(0x525252), rgb(0x404040), rgb(0x262626)],
    }
}
fn night() -> Theme {
    Theme {
        dark: true,
        background: rgb(0x0a0a0a),
        foreground: rgb(0xfafafa),
        card: rgb(0x171717),
        card_foreground: rgb(0xfafafa),
        popover: rgb(0x171717),
        popover_foreground: rgb(0xfafafa),
        primary: rgb(0xe5e5e5),
        primary_foreground: rgb(0x171717),
        secondary: rgb(0x262626),
        secondary_foreground: rgb(0xfafafa),
        muted: rgb(0x262626),
        muted_foreground: rgb(0xa1a1a1),
        accent: rgb(0x262626),
        accent_foreground: rgb(0xfafafa),
        destructive: rgb(0xff6467),
        border: tint(rgb(0xffffff), 0.1),
        input: tint(rgb(0xffffff), 0.15),
        ring: rgb(0x737373),
        sidebar: rgb(0x171717),
        sidebar_foreground: rgb(0xfafafa),
        sidebar_primary: rgb(0x1447e6),
        sidebar_primary_foreground: rgb(0xfafafa),
        sidebar_accent: rgb(0x262626),
        sidebar_accent_foreground: rgb(0xfafafa),
        sidebar_border: tint(rgb(0xffffff), 0.1),
        sidebar_ring: rgb(0x737373),
        chart: [rgb(0xd4d4d4), rgb(0x737373), rgb(0x525252), rgb(0x404040), rgb(0x262626)],
    }
}
impl Theme {
    pub fn new(dark: bool) -> Self {
        if dark { night() } else { light() }
    }
}
fn tint(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub mod radius {
    pub const XS: f32 = 2.;
    pub const SM: f32 = 6.;
    pub const MD: f32 = 8.;
    pub const LG: f32 = 10.;
    pub const XL: f32 = 14.;
    /// Any height ends up round.
    pub const FULL: f32 = 999.;
}
pub mod weight {
    pub const REGULAR: f32 = 400.;
    pub const MEDIUM: f32 = 500.;
    pub const SEMIBOLD: f32 = 600.;
}
/// Tailwind's text steps: `text_sm(weight::MEDIUM)`.
pub const fn text_xs(weight: f32) -> TextStyle {
    font(12., 16., weight)
}
pub const fn text_sm(weight: f32) -> TextStyle {
    font(14., 20., weight)
}
pub const fn text_base(weight: f32) -> TextStyle {
    font(16., 24., weight)
}
pub const fn text_lg(weight: f32) -> TextStyle {
    font(18., 28., weight)
}

pub fn shadow_xs(e: El) -> El {
    e.box_shadow(shade(1., 2., 0., 0.05)).shadow_outside()
}
pub fn shadow_sm(e: El) -> El {
    e.box_shadow(shade(1., 3., 0., 0.1)).box_shadow(shade(1., 2., -1., 0.1)).shadow_outside()
}
pub fn shadow_md(e: El) -> El {
    e.box_shadow(shade(4., 6., -1., 0.1)).box_shadow(shade(2., 4., -2., 0.1)).shadow_outside()
}
pub fn shadow_lg(e: El) -> El {
    e.box_shadow(shade(10., 15., -3., 0.1)).box_shadow(shade(4., 6., -4., 0.1)).shadow_outside()
}

/// Tailwind's `transition-colors`, `transition-all` and `transition-shadow`.
pub const EASE: Curve = bezier(0.15, 0.4, 0., 0.2, 1.);
/// What `animate-in` and `animate-out` use: CSS `ease`.
pub const fn pop_curve(secs: f32) -> Curve {
    Curve::tween(secs, Easing::EASE)
}
/// Color changes on hover and press take 150 ms.
pub fn eased(e: El) -> El {
    e.hover_motion(EASE, EASE).press_motion(EASE, EASE)
}
/// `focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50`.
pub fn focus_ring(e: El, t: &Theme) -> El {
    e.focus_border(t.ring).focus_ring(3., 0., t.ring.alpha(0.5))
}
/// `aria-invalid:border-destructive aria-invalid:ring-destructive/20`. The ring only shows
/// with focus, the border always.
pub fn invalid_ring(e: El, t: &Theme) -> El {
    let ring = t.destructive.alpha(if t.dark { 0.4 } else { 0.2 });
    e.border(1., t.destructive).focus_border(t.destructive).focus_ring(3., 0., ring)
}
/// Opens as a popover does: fades from 0, grows from 95%, slides 8 from its trigger. `side` is
/// where the surface sits. It closes without the slide.
pub fn popped(e: El, side: Side, secs: f32) -> El {
    popped_at(e, side, Align::Center, secs)
}
/// [`popped`] for a surface lined up with one end of its trigger, which grows from that end.
pub fn popped_at(e: El, side: Side, align: Align, secs: f32) -> El {
    let along = match align {
        Align::Start => 0.,
        Align::End => 1.,
        _ => 0.5,
    };
    let (anchor, offset) = match side {
        Side::Top => (Vec2::new(along, 1.), Vec2::new(0., 8.)),
        Side::Bottom => (Vec2::new(along, 0.), Vec2::new(0., -8.)),
        Side::Left => (Vec2::new(1., along), Vec2::new(8., 0.)),
        Side::Right => (Vec2::new(0., along), Vec2::new(-8., 0.)),
    };
    let mut open = Transition::scale_anchor(0.95, anchor);
    open.insertion.offset = offset;
    e.transition(open).transition_motion(pop_curve(secs), pop_curve(secs))
}
/// Where the surface keyed `key` really sits: the other side when there was no room on the one
/// asked for. Give the answer to [`popped_at`].
pub fn placed<S>(cx: &Cx<S>, key: &str, side: Side, align: Align) -> (Side, Align) {
    cx.anchor_placement(key).unwrap_or((side, align))
}
