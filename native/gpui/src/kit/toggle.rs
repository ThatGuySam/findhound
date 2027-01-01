//! shadcn's Toggle, and the macOS button that stays on.
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, Corners, Edges, ElementId, FocusHandle, IntoElement, Pixels,
    RenderOnce, Role, SharedString, Styled, Toggled, Window, div, prelude::*, px,
};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToggleVariant {
    #[default]
    Default,
    Outline,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToggleSize {
    Sm,
    #[default]
    Default,
    Lg,
}

#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    pressed: bool,
    look: Face,
    name: Option<SharedString>,
    disabled: bool,
    focus: Option<FocusHandle>,
    change: Option<super::checkbox::OnToggle>,
}

pub fn toggle(id: impl Into<ElementId>) -> Toggle {
    Toggle {
        id: id.into(),
        pressed: false,
        look: Face::default(),
        name: None,
        disabled: false,
        focus: None,
        change: None,
    }
}

impl Toggle {
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.look.icon = Some(icon);
        self
    }
    /// An icon with its own look while the toggle is on, such as a filled star.
    pub fn icon_on(mut self, icon: Icon) -> Self {
        self.look.icon_on = Some(icon);
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.look.label = Some(label.into());
        self
    }
    /// What screen readers call it, if it only shows an icon.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.look.variant = variant;
        self
    }
    pub fn outline(self) -> Self {
        self.variant(ToggleVariant::Outline)
    }
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.look.size = size;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.look.invalid = invalid;
        self
    }
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = match self.focus {
            Some(focus) => focus,
            None => own_focus(self.id.clone(), window, cx),
        };
        let pressed = self.pressed;
        let (state, now) = feel(self.id.clone(), Some(&focus), window, cx);
        let name = self.name.or_else(|| self.look.label.clone());
        let face = self.look.draw(&self.id, pressed, now, window, cx);
        div()
            .id(self.id)
            .flex_none()
            .role(Role::Button)
            .aria_toggled(Toggled::from(pressed))
            .when_some(name, |el, name| el.aria_label(name))
            .child(face)
            .when(self.disabled, |el| el.opacity(0.5))
            .when(!self.disabled, |el| {
                el.track_focus(&focus)
                    .feel(&state)
                    .when_some(self.change, |el, change| {
                        el.on_click(move |_: &ClickEvent, window, cx| change(!pressed, window, cx))
                    })
            })
    }
}

/// What a toggle looks like, alone or in a group.
pub(super) struct Face {
    pub icon: Option<Icon>,
    pub icon_on: Option<Icon>,
    pub label: Option<SharedString>,
    pub variant: ToggleVariant,
    pub size: ToggleSize,
    pub invalid: bool,
    /// In a group: wider at the sides, with only some of its corners and borders.
    pub grouped: bool,
    /// Clockwise from the top left, and clockwise from the top.
    pub corners: [bool; 4],
    pub borders: [bool; 4],
    /// The group draws the fill.
    pub bare: bool,
    /// A square of this size with its own content.
    pub tile: Option<(Pixels, AnyElement)>,
}
impl Default for Face {
    fn default() -> Self {
        Face {
            icon: None,
            icon_on: None,
            label: None,
            variant: ToggleVariant::Default,
            size: ToggleSize::Default,
            invalid: false,
            grouped: false,
            corners: [true; 4],
            borders: [true; 4],
            bare: false,
            tile: None,
        }
    }
}
impl Face {
    pub fn draw(
        self,
        id: &ElementId,
        on: bool,
        now: Feel,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let t = cx.theme().clone();
        let c = &t.color;
        let outline = self.variant == ToggleVariant::Outline;
        let (over, down) = (now.over, now.down);
        let (back, text) = if self.bare {
            (clear(), c.foreground)
        } else if t.swift() {
            let press = |color, share| {
                if down {
                    mix(c.foreground.alpha(1.), color, share)
                } else {
                    color
                }
            };
            match (outline, on) {
                (true, true) => (press(c.primary, 0.12), c.primary_foreground),
                (true, false) if down => (
                    press(c.secondary.alpha(1.), 0.1).alpha(c.secondary.a),
                    c.foreground,
                ),
                (true, false) => (c.secondary, c.foreground),
                (false, true) => (if down { c.pressed } else { c.control }, c.foreground),
                (false, false) => (
                    if down {
                        c.pressed
                    } else if over {
                        c.hover
                    } else {
                        c.control.opacity(0.)
                    },
                    c.foreground,
                ),
            }
        } else if on || over && outline {
            (c.accent, c.accent_foreground)
        } else if over {
            (c.muted, c.muted_foreground)
        } else if outline {
            // See `field` in the theme: a shadow would show through.
            (t.mode(c.background, clear()), c.foreground)
        } else {
            (clear(), c.foreground)
        };
        let quick = t.quick();
        // shadcn leaves the background out of the transition.
        let back = if t.swift() && !down {
            toward(id.clone(), "bg", back, quick.clone(), window, cx)
        } else {
            back
        };
        let text = toward(id.clone(), "text", text, quick.clone(), window, cx);
        let (height, side, size) = match self.size {
            ToggleSize::Sm => (t.height.sm, 6., t.pick(t.text.xs, t.text.sm)),
            ToggleSize::Default => (t.height.md, 8., t.text.sm),
            ToggleSize::Lg => (t.height.lg, 10., t.text.sm),
        };
        let side = match (self.grouped, t.swift()) {
            (false, _) => side,
            (true, false) => 12.,
            (true, true) => side + 3.,
        };
        let glyph = px(t.pick(
            if self.size == ToggleSize::Sm {
                13.
            } else {
                15.
            },
            16.,
        ));
        let radius = t.pick(px(f32::from(height) / 4.), t.radius.md);
        let corners = self
            .corners
            .map(|round| if round { radius } else { px(0.) });
        let [a, b, d, e] = corners;
        let corners = Corners {
            top_left: a,
            top_right: b,
            bottom_right: d,
            bottom_left: e,
        };
        let mut shape = plate(corners).bg(back);
        if outline && !self.bare {
            let line = if self.invalid {
                c.destructive
            } else if now.ring && !self.grouped {
                c.ring
            } else if t.swift() && on {
                mix(gpui::black(), c.primary, 0.12)
            } else {
                t.pick(c.border, c.input)
            };
            let [top, right, bottom, left] = self.borders.map(|b| px(f32::from(b as u8)));
            shape = shape.border(line).border_widths(Edges {
                top,
                right,
                bottom,
                left,
            });
            if !self.grouped {
                shape = shape.shadow(Shadow::Xs);
            }
        }
        // A group draws the ring itself, above the neighbours.
        if !self.grouped {
            let lit = f32::from(now.ring as u8);
            let amount = toward(id.clone(), "ring", lit, quick, window, cx);
            if amount > 0. {
                let (color, width) = ring(&t, self.invalid, amount);
                shape = shape.ring(color, width);
            }
        }
        let icon = match self.icon_on {
            Some(icon) if on => Some(icon),
            _ => self.icon,
        };
        div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .h(height)
            .min_w(height)
            .px(px(side))
            .gap(px(t.pick(5., 8.)))
            .text_size(size.size)
            .line_height(size.line)
            .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
            .text_color(text)
            .whitespace_nowrap()
            .child(shape)
            .children(icon.map(|icon| icon.draw(glyph, text)))
            .children(self.label.map(|label| div().relative().child(label)))
            .map(|el| match self.tile {
                Some((size, content)) => el.size(size).px_0().child(content),
                None => el,
            })
            .into_any_element()
    }
}
