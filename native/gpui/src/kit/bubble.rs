//! shadcn's Bubble: one message of a chat, with reactions on its edge.
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, Hsla, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, prelude::*, px, relative,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BubbleVariant {
    #[default]
    Default,
    Secondary,
    Muted,
    /// A soft version of the primary color.
    Tinted,
    Outline,
    /// No bubble at all. Long answers of an assistant read better that way.
    Ghost,
    Destructive,
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Bubble {
    id: ElementId,
    variant: BubbleVariant,
    end: bool,
    text: Option<SharedString>,
    children: Vec<AnyElement>,
    reactions: Option<Reactions>,
    click: Option<Click>,
}

pub fn bubble(id: impl Into<ElementId>) -> Bubble {
    Bubble {
        id: id.into(),
        variant: Default::default(),
        end: false,
        text: None,
        children: vec![],
        reactions: None,
        click: None,
    }
}

impl Bubble {
    pub fn variant(mut self, variant: BubbleVariant) -> Self {
        self.variant = variant;
        self
    }
    /// On the side of the person who writes.
    pub fn end(mut self) -> Self {
        self.end = true;
        self
    }
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }
    pub fn reactions(mut self, reactions: Reactions) -> Self {
        self.reactions = Some(reactions);
        self
    }
    /// The whole bubble becomes a button, such as a suggested answer.
    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.click = Some(Box::new(run));
        self
    }
}
impl ParentElement for Bubble {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

/// Background, text and border.
fn skin(t: &Theme, variant: BubbleVariant, over: bool) -> (Hsla, Hsla, Hsla) {
    let c = &t.color;
    let none = clear();
    let firmer = |color: Hsla| mix(c.foreground.alpha(1.), color, if over { 0.05 } else { 0. });
    match variant {
        BubbleVariant::Default => {
            let rest = c.primary.opacity(if over { t.pick(0.9, 0.8) } else { 1. });
            (rest, c.primary_foreground, none)
        }
        BubbleVariant::Secondary => (
            firmer(t.pick(c.background.blend(c.secondary), c.secondary)),
            c.secondary_foreground,
            t.pick(c.border, none),
        ),
        BubbleVariant::Muted => (
            if t.swift() && over {
                c.pressed
            } else {
                firmer(c.muted)
            },
            c.foreground,
            none,
        ),
        BubbleVariant::Tinted => {
            // shadcn's tint keeps the lightness and a part of the color, which its neutral
            // primary doesn't have. So it is a gray, 93% light or 30% in dark.
            let gray = match (over, t.dark) {
                (false, false) => 0.094,
                (true, false) => 0.167,
                (false, true) => 0.15,
                (true, true) => 0.2,
            };
            let blue = t.mode(0.15, 0.28) + if over { 0.07 } else { 0. };
            let tint = t.pick(
                c.primary.opacity(blue),
                mix(c.foreground, c.background, gray),
            );
            (tint, c.foreground, none)
        }
        BubbleVariant::Outline => {
            let hover = t.pick(c.hover, t.mode(c.muted, c.input.opacity(0.3)));
            let rest = t.pick(none, c.background);
            (
                if over { hover } else { rest },
                c.foreground,
                t.pick(c.input, c.border),
            )
        }
        BubbleVariant::Ghost => {
            let hover = t.pick(c.hover, c.muted.opacity(t.mode(1., 0.5)));
            (if over { hover } else { none }, c.foreground, none)
        }
        BubbleVariant::Destructive => {
            let share = t.mode(0.1, 0.2) + if over { 0.1 } else { 0. };
            (c.destructive.opacity(share), c.destructive, none)
        }
    }
}

impl RenderOnce for Bubble {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let clicks = self.click.is_some();
        let ghost = self.variant == BubbleVariant::Ghost;
        let focus = own_focus(self.id.clone(), window, cx);
        let (state, now) = feel(self.id.clone(), clicks.then_some(&focus), window, cx);
        let t = cx.theme().clone();
        let rtl = rtl(cx);
        let (background, text, border) = skin(&t, self.variant, clicks && now.over);
        let quick = t.quick();
        let background = toward(self.id.clone(), "bg", background, quick.clone(), window, cx);
        let amount = f32::from(now.ring as u8);
        let amount = toward(self.id.clone(), "ring", amount, quick, window, cx);
        let (ring_color, ring_width) = ring(&t, false, amount);
        // Messages on the Mac rounds bubbles until one line is a capsule.
        let radius = if ghost {
            px(0.)
        } else {
            t.pick(px(16.), t.radius.xl)
        };
        let shape = plate(radius)
            .bg(background)
            .border(mix(t.color.ring, border, amount))
            .ring(ring_color, ring_width);
        let size = t.text.sm.size;
        let content = div()
            .id(self.id)
            .relative()
            .max_w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .when(!ghost, |el| {
                el.px(t.pick(px(12.), px(13.))).py(t.pick(px(7.), px(9.)))
            })
            .text_size(size)
            .line_height(t.pick(t.text.sm.line, size * 1.625))
            .text_color(text)
            .read(rtl)
            .child(shape)
            // Above the shape, which covers whatever is not positioned.
            .children(self.text.clone().map(|text| div().relative().child(text)))
            .children(
                self.children
                    .into_iter()
                    .map(|el| div().relative().child(el)),
            )
            .when_some(self.click, |el, click| {
                el.role(gpui::Role::Button)
                    .when_some(self.text, |el, text| el.aria_label(text))
                    .track_focus(&focus)
                    .feel(&state)
                    .on_click(click)
            });
        let end = self.end;
        div()
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .max_w(relative(if ghost { 1. } else { 0.8 }))
            .when(end != rtl, |el| el.self_end().items_end())
            .when(end == rtl, |el| el.self_start().items_start())
            .child(content)
            .children(self.reactions)
    }
}

/// Small things on the edge of a bubble: emoji, or a button.
#[derive(IntoElement)]
pub struct Reactions {
    top: bool,
    start: bool,
    name: Option<SharedString>,
    behind: Option<Hsla>,
    bare: bool,
    children: Vec<AnyElement>,
}

/// At the bottom end, unless told otherwise.
pub fn reactions() -> Reactions {
    Reactions {
        top: false,
        start: false,
        name: None,
        behind: None,
        bare: false,
        children: vec![],
    }
}

impl Reactions {
    pub fn top(mut self) -> Self {
        self.top = true;
        self
    }
    pub fn start(mut self) -> Self {
        self.start = true;
        self
    }
    /// For screen readers, such as "Reactions: thumbs up".
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// The color behind the bubble, which separates the two. By default a card's.
    pub fn behind(mut self, color: Hsla) -> Self {
        self.behind = Some(color);
        self
    }
    /// No room around what is inside, for a button.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }
}
impl ParentElement for Reactions {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Reactions {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let rtl = rtl(cx);
        let height = t.pick(px(22.), px(24.));
        let behind = self
            .behind
            .unwrap_or(t.pick(t.color.background, t.color.card));
        // The bubble must not show through.
        let fill = behind.blend(t.color.muted);
        let out = -height * 0.75;
        div()
            .id("reactions")
            .absolute()
            .when(self.top, |el| el.top(out))
            .when(!self.top, |el| el.bottom(out))
            .when(self.start, |el| el.pin_start(rtl, px(12.)))
            .when(!self.start, |el| el.pin_end(rtl, px(12.)))
            .flow(rtl)
            .flex_none()
            .h(height)
            .items_center()
            .gap(px(4.))
            .when(!self.bare, |el| el.px(px(6.)))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(t.color.foreground)
            .whitespace_nowrap()
            .role(gpui::Role::Group)
            .when_some(self.name, |el, name| el.aria_label(name))
            .child(plate(height / 2.).bg(fill).ring(behind, px(3.)))
            .children(
                self.children
                    .into_iter()
                    .map(|el| div().relative().child(el)),
            )
    }
}

/// Bubbles of the same person, closer together.
pub fn bubble_group() -> BubbleGroup {
    BubbleGroup { children: vec![] }
}
#[derive(IntoElement)]
pub struct BubbleGroup {
    children: Vec<AnyElement>,
}
impl ParentElement for BubbleGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}
impl RenderOnce for BubbleGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .w_full()
            .min_w_0()
            .gap(cx.theme().pick(px(4.), px(8.)))
            .children(self.children)
    }
}
