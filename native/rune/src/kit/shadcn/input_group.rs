use super::input::{Input, shell};
use super::*;
use rune::{col, el, row, text};

/// Where an [`addon`] sits. Above and below give it a row of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Start,
    End,
    Above,
    Below,
}
/// Sizes of a button inside a group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    #[default]
    Xs,
    Sm,
    IconXs,
    IconSm,
}
enum Part {
    Icon(&'static Icon),
    Text(String),
    Keys(String),
    Button(button::Button, ButtonSize),
    Any(El),
    Space,
}
pub struct Addon {
    place: Place,
    parts: Vec<Part>,
    line: bool,
}
/// Icons, text or buttons beside the text of an [`input_group`].
pub fn addon(place: Place) -> Addon {
    Addon { place, parts: vec![], line: false }
}
impl Addon {
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.parts.push(Part::Icon(i));
        self
    }
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.parts.push(Part::Text(s.into()));
        self
    }
    /// A key cap.
    pub fn kbd(mut self, s: impl Into<String>) -> Self {
        self.parts.push(Part::Keys(s.into()));
        self
    }
    /// A button, which usually has the ghost variant here. Its own size is not used.
    pub fn button(mut self, b: button::Button, size: ButtonSize) -> Self {
        self.parts.push(Part::Button(b, size));
        self
    }
    /// Any other element, such as a spinner.
    pub fn child(mut self, e: El) -> Self {
        self.parts.push(Part::Any(e));
        self
    }
    /// Pushes what follows to the right.
    pub fn space(mut self) -> Self {
        self.parts.push(Part::Space);
        self
    }
    /// A line between this row and the text.
    pub fn line(mut self) -> Self {
        self.line = true;
        self
    }
    fn build(self, t: &Theme, over_area: bool, disabled: bool) -> El {
        let has_button = self.parts.iter().any(|p| matches!(p, Part::Button(..)));
        let has_keys = self.parts.iter().any(|p| matches!(p, Part::Keys(_)));
        // Buttons and key caps move closer to the edge: -0.45rem and -0.35rem.
        let side = 12. - if has_button { 7.2 } else if has_keys { 5.6 } else { 0. };
        let e = row().gap(8.).center_y();
        let (edge, inner) = (if over_area { 12. } else { 10. }, if self.line { 12. } else { 6. });
        let e = match self.place {
            Place::Start => e.py(6.).pl(side),
            Place::End => e.py(6.).pr(side),
            Place::Above => e.w_full().px(12.).pt(edge).pb(inner),
            Place::Below => e.w_full().px(12.).pb(edge).pt(inner),
        };
        let e = match (self.line, self.place) {
            (true, Place::Above) => e.border_sides([0., 0., 1., 0.], t.border).border_layout(),
            (true, Place::Below) => e.border_sides([1., 0., 0., 0.], t.border).border_layout(),
            _ => e,
        };
        let say = |s: String, style| text(s).font(style).color(t.muted_foreground);
        let e = e.children(self.parts.into_iter().map(|p| match p {
            Part::Icon(i) => glyph(i, 16., t.muted_foreground),
            Part::Text(s) => say(s, text_sm(weight::MEDIUM)),
            Part::Keys(s) => {
                let cap = row().h(20.).min_w(20.).px(4.).center().radius(5.).fill(t.muted);
                cap.child(say(s, text_xs(weight::MEDIUM)))
            }
            Part::Button(b, size) => group_button(b, size, t),
            Part::Any(e) => e,
            Part::Space => el().grow(1.),
        }));
        if disabled { e.opacity(0.5) } else { e }
    }
}
fn group_button(b: button::Button, size: ButtonSize, t: &Theme) -> El {
    match size {
        ButtonSize::Xs => b.size(button::Size::Sm).build(t).h(24.).px(8.).gap(4.).radius(5.),
        ButtonSize::Sm => b.size(button::Size::Sm).build(t).px(10.),
        ButtonSize::IconXs => b.size(button::Size::Icon).build(t).size(24., 24.).radius(5.),
        ButtonSize::IconSm => b.size(button::Size::IconSm).build(t),
    }
}

pub struct InputGroup {
    control: Input,
    addons: Vec<Addon>,
}
/// One box around an input or text area and its addons. The box takes the focus ring, and a
/// press on anything but a button goes to the text.
pub fn input_group(control: Input) -> InputGroup {
    InputGroup { control, addons: vec![] }
}
impl InputGroup {
    pub fn addon(mut self, a: Addon) -> Self {
        self.addons.push(a);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let c = self.control;
        let (key, disabled, invalid) = (format!("{}-box", c.key), c.disabled, c.invalid);
        let (focused, area) = (c.focused && !disabled, c.area);
        let has = |p| self.addons.iter().any(|a| a.place == p);
        let (above, below) = (has(Place::Above), has(Place::Below));
        let rows = above || below;
        let side = |p| if has(p) { 8. } else { 12. };
        let e = row().min_w(0.).pl(side(Place::Start)).pr(side(Place::End));
        let e = match area {
            Some((min, _)) => e.min_h(min).py(12.).items_start(),
            None if rows => {
                let (top, bottom) = (if below { 12. } else { 4. }, if above { 12. } else { 4. });
                e.h(36.).pt(top).pb(bottom).center_y()
            }
            None => e.center_y(),
        };
        let e = e.child(c.editor(t));
        let e = if disabled { e.opacity(0.5) } else { e };
        let (mut before, mut after) = (vec![], vec![]);
        for a in self.addons {
            let first = matches!(a.place, Place::Start | Place::Above);
            let a = a.build(t, area.is_some(), disabled);
            if first { before.push(a) } else { after.push(a) }
        }
        let shape = if rows { col() } else { row().center_y() };
        let shape = if rows || area.is_some() { shape } else { shape.h(36.) };
        let shape = shape.role("textbox").w_full().min_w(0.).children(before);
        let shape = shape.child(if rows { e.w_full() } else { e.grow(1.).shrink() });
        shell(shape.children(after), t, focused, invalid).key(key)
    }
}
