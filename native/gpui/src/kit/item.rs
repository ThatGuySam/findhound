//! shadcn's Item: a picture, a title with a description, and actions in a row. In the Swift
//! look it has the sizes of the result list.
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, ImageSource, IntoElement, ObjectFit,
    ParentElement, RenderOnce, StyleRefinement, Styled, Window, div, img, prelude::*, px,
};
use gpui_base::StyledExt;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ItemVariant {
    #[default]
    Default,
    Outline,
    Muted,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ItemSize {
    #[default]
    Default,
    Sm,
    Xs,
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The header and footer take a line of their own. Children stand between the text and
/// the actions.
#[derive(IntoElement)]
pub struct Item {
    id: ElementId,
    variant: ItemVariant,
    size: ItemSize,
    selected: bool,
    header: Option<AnyElement>,
    media: Option<AnyElement>,
    title: Option<AnyElement>,
    description: Option<AnyElement>,
    children: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    footer: Option<AnyElement>,
    focus: Option<FocusHandle>,
    click: Option<Click>,
    style: StyleRefinement,
}

pub fn item(id: impl Into<ElementId>) -> Item {
    Item {
        id: id.into(),
        variant: Default::default(),
        size: Default::default(),
        selected: false,
        header: None,
        media: None,
        title: None,
        description: None,
        children: vec![],
        actions: vec![],
        footer: None,
        focus: None,
        click: None,
        style: Default::default(),
    }
}

impl Item {
    pub fn variant(mut self, variant: ItemVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ItemSize) -> Self {
        self.size = size;
        self
    }
    /// The picked row of a list.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    /// One of [`item_icon`], [`item_image`] or [`item_media`].
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }
    pub fn title(mut self, title: impl IntoElement) -> Self {
        self.title = Some(item_title(title).into_any_element());
        self
    }
    /// At most two lines.
    pub fn description(mut self, text: impl IntoElement) -> Self {
        self.description = Some(item_description(text).into_any_element());
        self
    }
    /// Something at the end. Add more than one for several buttons.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    /// Makes the whole item a link.
    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.click = Some(Box::new(run));
        self
    }
}
impl Styled for Item {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for Item {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Item {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let own = own_focus(self.id.clone(), window, cx);
        let focus = self.focus.unwrap_or(own);
        let (state, now) = feel(self.id.clone(), Some(&focus), window, cx);
        let t = cx.theme().clone();
        let c = &t.color;
        let live = self.click.is_some();
        let (rest, border) = match self.variant {
            ItemVariant::Default => (clear(), clear()),
            ItemVariant::Outline => (t.pick(c.card, clear()), c.border),
            ItemVariant::Muted => (t.pick(c.hover, c.muted.opacity(0.5)), clear()),
        };
        let mut background = if self.selected {
            c.picked
        } else if live && now.down {
            t.pick(c.picked, c.hover)
        } else if live && now.over {
            c.hover
        } else {
            rest
        };
        let mut line = border;
        let mut amount = f32::from((live && now.ring) as u8);
        if live && !t.swift() {
            // Swift rows change at once.
            let quick = over(100, ease_in_out());
            background = toward(self.id.clone(), "bg", background, quick.clone(), window, cx);
            amount = toward(self.id.clone(), "ring", amount, quick, window, cx);
        }
        if live && now.ring {
            line = c.ring;
        }
        let mut shape = plate(t.pick(t.radius.lg, t.radius.md))
            .bg(background)
            .border(line);
        if amount > 0. {
            let (color, width) = ring(&t, false, amount);
            shape = shape.ring(color, width);
        }
        // Gap, sides, above and below.
        let (gap, x, y) = match (self.size, t.swift()) {
            (ItemSize::Default, false) => (16., 17., 17.),
            (ItemSize::Sm, false) => (10., 17., 13.),
            (ItemSize::Xs, false) => (8., 11., 9.),
            (ItemSize::Default, true) => (12., 12., 10.),
            (ItemSize::Sm, true) => (12., 10., 7.),
            (ItemSize::Xs, true) => (8., 8., 4.),
        };
        let two = self.description.is_some() && !t.swift();
        let media = self.media.map(|media| {
            // Next to two lines of text it lines up with the first one.
            div()
                .flex_none()
                .when(two, |el| el.self_start().relative().top(px(2.)))
                .child(media)
        });
        let words = (self.title.is_some() || self.description.is_some()).then(|| {
            item_content()
                .children(self.title)
                .children(self.description)
        });
        let actions = (!self.actions.is_empty()).then(|| item_actions().children(self.actions));
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(gap))
            .px(px(x))
            .py(px(y))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .refine_style(&self.style)
            .child(shape)
            .children(self.header.map(item_bar))
            .children(media)
            .children(words)
            .children(self.children)
            .children(actions)
            .children(self.footer.map(item_bar))
            .when_some(self.click, |el, click| {
                el.role(gpui::Role::Link)
                    .track_focus(&focus)
                    .feel(&state)
                    .on_click(click)
            })
    }
}

fn item_bar(content: AnyElement) -> gpui::Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(content)
}

/// Items below each other. Give it a gap with `gap()`.
pub fn item_group(id: impl Into<ElementId>) -> gpui::Stateful<gpui::Div> {
    div().id(id).role(gpui::Role::List).flex().flex_col()
}
/// A line between two items of a group.
pub fn item_separator() -> Separator {
    separator()
}

/// A column of text. The first one takes the free room, `flex_none()` stops that.
pub fn item_content() -> Slot {
    slot(|el, t| {
        el.flex()
            .flex_1()
            .min_w_0()
            .flex_col()
            .gap(px(t.pick(2., 4.)))
    })
}
pub fn item_title(title: impl IntoElement) -> Slot {
    slot(|el, t| {
        el.flex()
            .items_center()
            .gap(px(8.))
            .text_size(t.pick(t.text.base, t.text.sm).size)
            .line_height(t.pick(t.text.base.line, px(19.25)))
            .font_weight(MEDIUM)
    })
    .child(title)
}
pub fn item_description(text: impl IntoElement) -> Slot {
    slot(|el, t| {
        el.text_size(t.pick(px(11.5), t.text.sm.size))
            .line_height(t.pick(px(15.), px(21.)))
            .text_color(t.pick(t.color.quiet, t.color.muted_foreground))
            .line_clamp(2)
    })
    .child(text)
}
pub fn item_actions() -> Slot {
    slot(|el, t| el.flex().flex_none().items_center().gap(px(t.pick(6., 8.))))
}

/// Anything without a tile, such as an avatar.
pub fn item_media(media: impl IntoElement) -> Slot {
    slot(|el, _| {
        el.flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(8.))
    })
    .child(media)
}
/// A symbol on a tile.
pub fn item_icon(icon: Icon) -> Slot {
    slot(move |el, t| {
        let c = &t.color;
        let shape = t.pick(
            plate(px(6.5)).bg(c.control),
            plate(t.radius.sm).bg(c.muted).border(c.border),
        );
        let color = t.pick(c.muted_foreground, c.foreground);
        el.relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(t.pick(28., 32.)))
            .child(shape)
            .child(icon.draw(px(t.pick(15., 16.)), color))
    })
}
/// A picture that fills a square with round corners.
pub fn item_image(source: impl Into<ImageSource>) -> Slot {
    let source = source.into();
    slot(move |el, t| {
        let radius = t.pick(px(6.5), t.radius.sm);
        el.flex_none().size(px(t.pick(32., 40.))).child(
            img(source)
                .size_full()
                .rounded(radius)
                .object_fit(ObjectFit::Cover),
        )
    })
}
