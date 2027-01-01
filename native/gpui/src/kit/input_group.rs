//! shadcn's InputGroup: a field with icons, words, keys or buttons in the same box.
use super::input::{Shell, shell};
use super::*;
use gpui::{
    AnyElement, App, Corners, Edges, ElementId, FocusHandle, Focusable, IntoElement, MouseButton,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Styled, Window, div, prelude::*, px,
};

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Start,
    End,
    Above,
    Below,
}

enum Control {
    Input(Input),
    Textarea(Textarea),
}

#[derive(IntoElement)]
pub struct InputGroup {
    id: ElementId,
    control: Option<Control>,
    addons: Vec<(Place, Addon)>,
    corners: Option<Corners<Pixels>>,
    borders: Option<Edges<Pixels>>,
}

/// The whole box shows the focus and the state of the field in it. An input or textarea
/// given here needs no `bare()`.
pub fn input_group(id: impl Into<ElementId>) -> InputGroup {
    InputGroup {
        id: id.into(),
        control: None,
        addons: vec![],
        corners: None,
        borders: None,
    }
}

impl InputGroup {
    pub fn input(mut self, input: Input) -> Self {
        self.control = Some(Control::Input(input));
        self
    }
    pub fn textarea(mut self, textarea: Textarea) -> Self {
        self.control = Some(Control::Textarea(textarea));
        self
    }
    /// In front of the text.
    pub fn start(self, addon: Addon) -> Self {
        self.put(Place::Start, addon)
    }
    /// After the text.
    pub fn end(self, addon: Addon) -> Self {
        self.put(Place::End, addon)
    }
    /// A row of its own over the text.
    pub fn above(self, addon: Addon) -> Self {
        self.put(Place::Above, addon)
    }
    /// A row of its own under the text.
    pub fn below(self, addon: Addon) -> Self {
        self.put(Place::Below, addon)
    }
    fn put(mut self, place: Place, addon: Addon) -> Self {
        self.addons.push((place, addon));
        self
    }
    /// For joined controls: the corners that stay round, and the sides with a border.
    pub fn joined(mut self, corners: Corners<Pixels>, borders: Edges<Pixels>) -> Self {
        self.corners = Some(corners);
        self.borders = Some(borders);
        self
    }
}

/// What stands beside or above the text of an [`input_group`].
#[derive(Default)]
pub struct Addon {
    children: Vec<Piece>,
    snug: bool,
    line: bool,
}
enum Piece {
    Text(SharedString),
    Icon(Icon),
    Other(AnyElement),
}
pub fn addon() -> Addon {
    Addon::default()
}
impl Addon {
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.children.push(Piece::Text(text.into()));
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.children.push(Piece::Icon(icon));
        self
    }
    /// A button or key cap, which sits closer to the edge than text. See
    /// [`input_group_button`].
    pub fn snug(mut self, child: impl IntoElement) -> Self {
        self.snug = true;
        self.child(child)
    }
    /// Everything after this moves to the right end of the row.
    pub fn space(self) -> Self {
        self.child(div().flex_1())
    }
    /// A line between this row and the text.
    pub fn line(mut self) -> Self {
        self.line = true;
        self
    }
}
impl ParentElement for Addon {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements.into_iter().map(Piece::Other))
    }
}

/// A button that fits into an [`input_group`]. Sizes are Xs, Sm, IconXs and IconSm.
pub fn input_group_button(id: impl Into<ElementId>, size: ButtonSize, cx: &App) -> Button {
    let t = cx.theme();
    let small = matches!(size, ButtonSize::Xs | ButtonSize::IconXs);
    let button = button(id).size(size).variant(ButtonVariant::Ghost).quiet();
    let button = match size {
        ButtonSize::Xs => button.fit(t.pick(t.text.xs, t.text.sm), px(t.pick(7., 8.)), px(14.)),
        ButtonSize::Sm => button.fit(t.text.sm, px(10.), px(16.)),
        ButtonSize::IconXs => button.fit(t.text.sm, px(0.), px(t.pick(13., 16.))),
        _ => button,
    };
    if small {
        button.joined(Corners::all(px(5.)), Edges::all(px(1.)))
    } else {
        button
    }
}

impl Addon {
    fn draw(self, place: Place, tall: bool, faded: bool, t: &Theme) -> AnyElement {
        let row = matches!(place, Place::Above | Place::Below);
        let side = match (row, self.snug) {
            // Buttons keep the same distance to the edge on three sides.
            (false, true) => t.pick(px(4.), px(6.)),
            _ => t.pick(px(8.), px(13.)),
        };
        let quiet = t.color.muted_foreground;
        let glyph = px(t.pick(14., 16.));
        let deep = t.pick(
            px(if tall { 8. } else { 6. }),
            px(if tall { 13. } else { 11. }),
        );
        let children = self.children.into_iter().map(|piece| match piece {
            Piece::Text(text) => div().whitespace_nowrap().child(text).into_any_element(),
            Piece::Icon(icon) => icon.draw(glyph, quiet).into_any_element(),
            Piece::Other(el) => el,
        });
        let text = t.text.sm;
        let inner = t.pick(px(5.), px(6.));
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(t.pick(px(6.), px(8.)))
            .text_size(text.size)
            .line_height(text.line)
            .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
            .text_color(quiet)
            .when(faded, |el| el.opacity(0.5))
            .map(|el| match place {
                Place::Start => el.pl(side),
                Place::End => el.pr(side),
                Place::Above => el.w_full().px(side).pt(deep).pb(inner),
                Place::Below => el.w_full().px(side).pb(deep).pt(inner),
            })
            .when(self.line, |el| {
                let line = div().absolute().left(px(1.)).right(px(1.)).h(px(1.));
                let line = line.bg(t.color.border);
                match place {
                    Place::Above => el.pb(deep).child(line.bottom_0()),
                    Place::Below => el.pt(deep).child(line.top_0()),
                    _ => el,
                }
            })
            .children(children)
            .into_any_element()
    }
}

impl RenderOnce for InputGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let has = |place| self.addons.iter().any(|(at, _)| *at == place);
        let (start, end) = (has(Place::Start), has(Place::End));
        let (above, below) = (has(Place::Above), has(Place::Below));
        let side = t.pick(px(8.), px(13.));
        let near = t.pick(px(6.), px(8.));
        let left = if start { near } else { side };
        let right = if end { near } else { side };
        let tall = matches!(self.control, Some(Control::Textarea(_)));
        let mut focus: Option<FocusHandle> = None;
        let (mut disabled, mut invalid) = (false, false);
        let control = self.control.take().map(|control| match control {
            Control::Input(mut input) => {
                focus = Some(input.resolve(window, cx).focus_handle(cx));
                (disabled, invalid) = input.is_off();
                let line = t.text.sm.line;
                // A row above or below brings its own space.
                let (near, far) = t.pick((px(2.), px(7.)), (px(4.), px(12.)));
                let (top, bottom) = match (above, below) {
                    (false, false) => Default::default(),
                    (true, true) => (near, near),
                    (true, false) => (near, far),
                    (false, true) => (far, near),
                };
                let plain = !above && !below;
                let field = input.bare().padding(left, right);
                let field = field.height(if plain { t.height.md } else { line });
                let space = div().flex_1().min_w_0().pt(top).pb(bottom);
                space.child(field).into_any_element()
            }
            Control::Textarea(mut area) => {
                focus = Some(area.resolve(window, cx).focus_handle(cx));
                (disabled, invalid) = area.is_off();
                let y = t.pick(px(6.), px(12.));
                let padding = Edges {
                    top: y,
                    bottom: y,
                    left,
                    right,
                };
                let area = area.bare().padding(padding);
                div()
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .child(area)
                    .into_any_element()
            }
        });
        let look = Shell {
            focused: focus.as_ref().is_some_and(|f| f.is_focused(window)),
            invalid,
            disabled,
            corners: self.corners,
            borders: self.borders,
        };
        let back = shell(&self.id, look, window, cx);
        let mut places: [Vec<AnyElement>; 4] = Default::default();
        for (place, addon) in self.addons {
            places[place as usize].push(addon.draw(place, tall, disabled, &t));
        }
        let [start, end, above, below] = places;
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .role(Role::Group)
            .when(!disabled, |el| {
                el.cursor_text().when_some(focus, |el, focus| {
                    el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        // A button in the group already took this press.
                        if !window.default_prevented() {
                            focus.focus(window, cx);
                            window.prevent_default();
                        }
                    })
                })
            })
            .child(back)
            .children(above)
            .child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .children(start)
                    .children(control)
                    .children(end),
            )
            .children(below)
    }
}
