use super::*;
use rune::{Tx, col, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Default,
    Secondary,
    Muted,
    Tinted,
    Outline,
    Ghost,
    Destructive,
}
/// Which side of the row something sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    End,
}
impl Variant {
    /// The text color. Use it for content that you draw yourself.
    pub fn ink(self, t: &Theme) -> Color {
        match self {
            Self::Default => t.primary_foreground,
            Self::Secondary => t.secondary_foreground,
            Self::Destructive => t.destructive,
            _ => t.foreground,
        }
    }
    fn fills(self, t: &Theme) -> (Color, Color) {
        let grey = |l| rune::oklch(l, 0., 0.);
        match self {
            Self::Default => (t.primary, t.primary.alpha(0.8)),
            Self::Secondary => (t.secondary, t.secondary.mix(t.foreground, 0.05)),
            Self::Muted => (t.muted, t.muted.mix(t.foreground, 0.05)),
            Self::Tinted if t.dark => (grey(0.3), grey(0.35)),
            Self::Tinted => (grey(0.93), grey(0.88)),
            Self::Outline => (t.background, if t.dark { t.input.alpha(0.045) } else { t.muted }),
            Self::Ghost => (t.muted.alpha(0.), t.muted.alpha(if t.dark { 0.5 } else { 1. })),
            Self::Destructive if t.dark => (t.destructive.alpha(0.2), t.destructive.alpha(0.3)),
            Self::Destructive => (t.destructive.alpha(0.1), t.destructive.alpha(0.2)),
        }
    }
}
pub struct Bubble {
    body: El,
    said: String,
    plain: bool,
    variant: Variant,
    align: Align,
    reactions: Vec<El>,
    top: bool,
    start: bool,
    press: Option<(String, head::Acts)>,
}
fn new(body: El, said: String, plain: bool) -> Bubble {
    let (variant, align) = (Variant::Default, Align::Start);
    Bubble { body, said, plain, variant, align, reactions: vec![], top: false, start: false, press: None }
}
/// A chat bubble with text.
pub fn bubble(label: impl Into<String>) -> Bubble {
    let said: String = label.into();
    new(text(said.clone()).font(font(14., 22.75, weight::REGULAR)).wrap().selectable(true), said, true)
}
/// A bubble around your own content, colored with [`Variant::ink`].
pub fn bubble_with(body: El) -> Bubble {
    new(body, String::new(), false)
}
/// Bubbles from one person, 8 apart.
pub fn bubble_group(bubbles: impl IntoIterator<Item = El>) -> El {
    col().w_full().min_w(0.).gap(8.).children(bubbles)
}
impl Bubble {
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    /// A small pill that hangs over the bottom end corner.
    pub fn reactions(mut self, all: impl IntoIterator<Item = El>) -> Self {
        self.reactions = all.into_iter().collect();
        self
    }
    /// Puts the reactions on the top edge, or at the start.
    pub fn reactions_at(mut self, top: bool, start: bool) -> Self {
        (self.top, self.start) = (top, start);
        self
    }
    /// Makes the bubble a button.
    pub fn on_press<S: 'static>(mut self, key: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = head::Acts::new();
        acts.press_tx(f);
        self.press = Some((key.into(), acts));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (fill, over) = self.variant.fills(t);
        let ghost = self.variant == Variant::Ghost;
        let body = if self.plain { self.body.color(self.variant.ink(t)) } else { self.body };
        let mut e = col().min_w(0.).max_w_full().child(body);
        if !ghost {
            e = e.px(12.).py(8.).radius(radius::XL).fill(fill);
        }
        if self.variant == Variant::Outline {
            e = e.border(1., t.border);
        }
        if let Some((key, acts)) = self.press {
            e = eased(focus_ring(e.fill(fill).hover_fill(over), t));
            if ghost {
                e = e.radius(radius::XL).px(12.).py(8.);
            }
            e = head::Button::new(e).label(self.said).with_acts(acts).build().key(key);
        }
        let mut held = col().min_w(0.).max_w_frac(if ghost { 1. } else { 0.8 }).child(e);
        if !self.reactions.is_empty() {
            let mut ring = shade(0., 0., 3., 1.);
            ring.color = t.card;
            // Three quarters of the 24 high pill hang outside.
            let (top, bottom) = if self.top { (Some(-18.), None) } else { (None, Some(-18.)) };
            let (left, right) = if self.start { (Some(12.), None) } else { (None, Some(12.)) };
            let pill = row().center().gap(4.).px(6.).h(24.).radius(radius::FULL).fill(t.muted).box_shadow(ring);
            held = held.child(pill.children(self.reactions).pin(left, top, right, bottom));
        }
        let line = col().w_full().min_w(0.).child(held);
        if self.align == Align::End { line.items_end() } else { line.items_start() }
    }
}
/// An emoji or a count for [`Bubble::reactions`].
pub fn reaction(label: impl Into<String>, t: &Theme) -> El {
    text(label.into()).font(text_sm(weight::REGULAR)).color(t.foreground)
}
/// A reaction that can be pressed.
pub fn reaction_button<S: 'static>(
    key: impl Into<String>, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static, t: &Theme,
) -> El {
    let said: String = label.into();
    let mut acts = head::Acts::new();
    acts.press_tx(f);
    let e = row().center().h(20.).px(4.).radius(radius::FULL).hover_fill(t.foreground.alpha(0.08));
    let e = eased(focus_ring(e.child(reaction(said.clone(), t)), t));
    head::Button::new(e).label(said).with_acts(acts).build().key(key.into())
}
