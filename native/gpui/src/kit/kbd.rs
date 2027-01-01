//! A key as it is printed on the keyboard, and keys that belong together.
use super::*;
use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

#[derive(Clone, IntoElement)]
pub struct Kbd {
    key: SharedString,
    icon: Option<Icon>,
    tooltip: bool,
}

/// One cap with a key's sign or name, such as ⌘ or Ctrl. Screen readers skip it, so say
/// the shortcut in the name of the button beside it.
pub fn kbd(key: impl Into<SharedString>) -> Kbd {
    Kbd {
        key: key.into(),
        icon: None,
        tooltip: false,
    }
}

impl Kbd {
    /// Show an icon in place of the sign.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// The colors for a cap inside a tooltip, which has the opposite background.
    pub fn in_tooltip(mut self, yes: bool) -> Self {
        self.tooltip = yes;
        self
    }
}

impl RenderOnce for Kbd {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let c = &t.color;
        let (mut background, mut text) = (t.pick(c.control, c.muted), c.muted_foreground);
        if self.tooltip && !t.swift() {
            background = c.background.opacity(t.mode(0.2, 0.1));
            text = c.background;
        }
        // A single sign stays square in the Swift look.
        let long = self.key.chars().count() > 1;
        let side = t.pick(if long { 3. } else { 0. }, 4.);
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .h(px(20.))
            .min_w(px(20. + t.pick(2. * side, 0.)))
            .px(px(side))
            .text_size(t.text.xs.size)
            .line_height(t.text.xs.line)
            .font_family(t.font.clone())
            .font_weight(MEDIUM)
            .text_color(text)
            .whitespace_nowrap()
            .child(plate(t.pick(px(5.), t.radius.sm)).bg(background))
            .map(|el| match self.icon {
                Some(icon) => el.child(icon.draw(px(12.), text)),
                None => el.child(self.key),
            })
    }
}

/// Keys next to each other. Take any element, so a plus sign can stand between two caps.
pub fn kbd_group() -> Slot {
    slot(|el, t| {
        el.flex()
            .flex_none()
            .items_center()
            .gap(px(t.pick(3., 4.)))
            .text_color(t.color.muted_foreground)
    })
}

/// A shortcut with one cap for each key, such as `["⌘", "K"]`.
pub fn kbd_keys<K: Into<SharedString>>(keys: impl IntoIterator<Item = K>) -> Slot {
    kbd_group().children(keys.into_iter().map(kbd))
}
