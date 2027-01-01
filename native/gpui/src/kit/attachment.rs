//! shadcn's Attachment: a file or picture that is added to a message.
use super::calendar::child_id;
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, Hsla, ImageSource, IntoElement, MouseButton,
    ObjectFit, ParentElement, Pixels, RenderOnce, ScrollHandle, SharedString, Styled, Window, div,
    img, linear_color_stop, linear_gradient, point, prelude::*, px,
};
use std::{rc::Rc, time::Duration};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttachmentState {
    /// Chosen, but not sent yet.
    Idle,
    Uploading,
    Processing,
    Error,
    #[default]
    Done,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttachmentSize {
    Xs,
    Sm,
    #[default]
    Default,
}

enum Media {
    Icon(Icon),
    Image(ImageSource),
    Other(AnyElement),
}
type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Attachment {
    id: ElementId,
    state: AttachmentState,
    size: AttachmentSize,
    vertical: bool,
    width: Option<Pixels>,
    fill: bool,
    media: Option<Media>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    actions: Vec<AnyElement>,
    open: Option<Click>,
}

pub fn attachment(id: impl Into<ElementId>) -> Attachment {
    Attachment {
        id: id.into(),
        state: Default::default(),
        size: Default::default(),
        vertical: false,
        width: None,
        fill: false,
        media: None,
        title: None,
        description: None,
        actions: vec![],
        open: None,
    }
}

impl Attachment {
    pub fn state(mut self, state: AttachmentState) -> Self {
        self.state = state;
        self
    }
    pub fn size(mut self, size: AttachmentSize) -> Self {
        self.size = size;
        self
    }
    /// A tall card with the picture above the name.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }
    /// As wide as there is room.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.media = Some(Media::Icon(icon));
        self
    }
    /// A picture of the content. It stays pale until the upload is done.
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.media = Some(Media::Image(image.into()));
        self
    }
    /// Anything else on the tile, such as a spinner.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(Media::Other(media.into_any_element()));
        self
    }
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    /// A button at the end, which works on its own. See [`attachment_action`].
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
    /// A click anywhere else on the card.
    pub fn on_open(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(run));
        self
    }
}

/// The small ghost button that attachments have. Other buttons work too.
pub fn attachment_action(
    id: impl Into<ElementId>,
    icon: Icon,
    name: impl Into<SharedString>,
) -> Button {
    button(id)
        .icon(icon)
        .name(name)
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::IconXs)
}

/// Gap, side and vertical padding, padding around a picture alone, tile and its radius.
fn metrics(t: &Theme, size: AttachmentSize) -> (f32, f32, f32, f32, f32, Pixels) {
    let r = t.radius;
    match size {
        AttachmentSize::Default => (8., 10., 8., 8., t.pick(36., 40.), t.pick(r.md, r.lg)),
        AttachmentSize::Sm => (
            t.pick(8., 10.),
            8.,
            6.,
            6.,
            t.pick(30., 32.),
            t.pick(r.md, r.lg),
        ),
        AttachmentSize::Xs => (6., 6., 4., 4., t.pick(24., 28.), t.pick(r.sm, r.md)),
    }
}

impl RenderOnce for Attachment {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use AttachmentState as S;
        let clicks = self.open.is_some();
        let focus = own_focus(self.id.clone(), window, cx);
        let (state, now) = feel(self.id.clone(), clicks.then_some(&focus), window, cx);
        let t = cx.theme().clone();
        let rtl = rtl(cx);
        let c = &t.color;
        let quick = t.quick();
        let xs = self.size == AttachmentSize::Xs;
        let (gap, wide, tall, alone, tile, corner) = metrics(&t, self.size);
        let named = self.title.is_some() || self.description.is_some();
        let failed = self.state == S::Error;
        let busy = matches!(self.state, S::Uploading | S::Processing);
        let whole = matches!(self.state, S::Done | S::Idle);

        let rest = c.card;
        let hover = t.pick(c.hover, c.card.blend(c.muted.opacity(0.5)));
        let background = if clicks && now.over { hover } else { rest };
        let background = toward(self.id.clone(), "bg", background, quick.clone(), window, cx);
        let border = if failed {
            c.destructive.opacity(0.3)
        } else if self.state == S::Idle {
            t.pick(c.input, c.border)
        } else {
            c.border
        };
        let border = toward(self.id.clone(), "line", border, quick.clone(), window, cx);
        let amount = f32::from(now.ring as u8);
        let amount = toward(self.id.clone(), "ring", amount, quick, window, cx);
        // The tile sits 9 from the edge, so the card's corner is rounder by that much.
        let radius = if xs { t.radius.lg } else { t.radius.xl };
        let (ring_color, ring_width) = ring(&t, false, amount);
        let mut shape = plate(radius)
            .bg(background)
            .border(border)
            .ring(ring_color, t.pick(ring_width, px(1.)));
        if self.state == S::Idle {
            shape = shape.dashed();
        }

        let (back, ink) = if failed {
            (c.destructive.opacity(0.1), c.destructive)
        } else {
            (c.muted, c.foreground)
        };
        let glyph = match (self.vertical, xs) {
            (true, _) => 24.,
            (_, true) => t.pick(13., 14.),
            _ => 16.,
        };
        let vertical = self.vertical;
        let width = self
            .width
            .or(vertical.then_some(px(if named { 120. } else { 96. })));
        let media = self.media.map(|media| {
            let picture = matches!(media, Media::Image(_));
            // Square, as wide as the card allows.
            let side = match width {
                Some(width) if vertical => width - px(2. + 2. * if named { wide } else { alone }),
                _ => px(tile),
            };
            div()
                .relative()
                .flex()
                .flex_none()
                .size(side)
                .items_center()
                .justify_center()
                .overflow_hidden()
                .text_color(ink)
                .child(plate(corner).bg(back))
                .when(picture && !whole, |el| el.opacity(0.6))
                .child(match media {
                    Media::Icon(icon) => icon.draw(px(glyph), ink).relative().into_any_element(),
                    Media::Image(image) => img(image)
                        .relative()
                        .size_full()
                        .rounded(corner)
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                    Media::Other(el) => div().relative().child(el).into_any_element(),
                })
        });

        let text = match self.size {
            AttachmentSize::Default => t.text.sm.size,
            _ => t.text.xs.size,
        };
        let content = named.then(|| {
            let title = self.title.clone().map(|title| {
                let title = if busy {
                    let id = child_id(&self.id, "shimmer");
                    shimmer(id, title, c.card_foreground).into_any_element()
                } else {
                    title.into_any_element()
                };
                div()
                    .truncate()
                    .font_weight(MEDIUM)
                    .line_height(text * 1.25)
                    .child(title)
            });
            div()
                .relative()
                .min_w_0()
                .flex_1()
                .when(vertical, |el| el.w_full().flex_none().px(px(4.)))
                .read(rtl)
                .children(title)
                .children(self.description.map(|description| {
                    div()
                        .mt(px(2.))
                        .truncate()
                        .text_size(t.text.xs.size)
                        .line_height(t.text.xs.line)
                        .text_color(if failed {
                            c.destructive.opacity(0.8)
                        } else {
                            c.muted_foreground
                        })
                        .child(description)
                }))
        });
        let actions = (!self.actions.is_empty()).then(|| {
            div()
                .flow(rtl)
                .flex_none()
                .items_center()
                .when(vertical, |el| {
                    el.absolute().top(px(12.)).pin_end(rtl, px(12.)).gap(px(4.))
                })
                .when(!vertical, |el| el.relative())
                // A press here is not one on the card.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(self.actions)
        });
        let (side, top) = if named { (wide, tall) } else { (alone, alone) };
        div()
            .id(self.id)
            .relative()
            .flow(rtl)
            .flex_none()
            .max_w_full()
            .min_w_0()
            .gap(px(gap))
            // Plus the border, which takes no room in a plate.
            .px(px(side + 1.))
            .py(px(top + 1.))
            .when(vertical, |el| el.flex_col().items_start())
            .when(!vertical, |el| el.items_center().min_w(px(160.)))
            .when_some(width, |el, width| el.w(width))
            .when(self.fill, |el| el.w_full())
            .text_size(text)
            .line_height(text * 1.25)
            .text_color(c.card_foreground)
            .role(if clicks {
                gpui::Role::Button
            } else {
                gpui::Role::Group
            })
            .when_some(self.title, |el, title| el.aria_label(title))
            .child(shape)
            .children(media)
            .children(content)
            .children(actions)
            .when_some(self.open, |el, open| {
                el.track_focus(&focus)
                    .feel(&state)
                    .on_click(move |event, window, cx| open(event, window, cx))
            })
    }
}

/// Attachments in a row that scrolls sideways, stops at the start of one and fades out at
/// both ends.
#[derive(IntoElement)]
pub struct AttachmentGroup {
    id: ElementId,
    fade: Option<Hsla>,
    children: Vec<AnyElement>,
}
pub fn attachment_group(id: impl Into<ElementId>) -> AttachmentGroup {
    AttachmentGroup {
        id: id.into(),
        fade: None,
        children: vec![],
    }
}
impl AttachmentGroup {
    /// The color behind it, into which the ends fade. By default the window's.
    pub fn fade(mut self, color: Hsla) -> Self {
        self.fade = Some(color);
        self
    }
}
impl ParentElement for AttachmentGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

#[derive(Default)]
struct Row {
    scroll: ScrollHandle,
    /// Counts scroll events, to notice when they end.
    turn: usize,
    placed: bool,
}

/// Move to the nearest attachment once the wheel rests.
fn settle(row: &Entity<Row>, rtl: bool, window: &mut Window, cx: &mut App) {
    let turn = row.update(cx, |row, _| {
        row.turn += 1;
        row.turn
    });
    let quiet = still(cx);
    let row = row.downgrade();
    window
        .spawn(cx, async move |cx| {
            let timer = cx.background_executor().clone();
            timer.timer(Duration::from_millis(120)).await;
            let goal = row.read_with(cx, |row, _| {
                let (scroll, end) = (&row.scroll, row.scroll.max_offset().x);
                let (now, left) = (scroll.offset().x, scroll.bounds().left());
                let right = scroll.bounds().right();
                let gap = |n: usize| {
                    let item = scroll.bounds_for_item(n)?;
                    // How far the item is from where it would rest.
                    let off = if rtl {
                        item.right() - right
                    } else {
                        item.left() - left
                    };
                    Some((now - off).clamp(-end, px(0.)))
                };
                let goals = (0..scroll.children_count()).filter_map(gap);
                let near = goals.min_by_key(|goal| (*goal - now).abs());
                near.map(|near| (now, near))
            });
            let Ok(Some((from, to))) = goal else { return };
            let steps = if quiet { 1 } else { 14 };
            for step in 1..=steps {
                let share = 1. - (1. - step as f32 / steps as f32).powi(3);
                let moved = row.update(cx, |row, cx| {
                    if row.turn == turn {
                        let y = row.scroll.offset().y;
                        row.scroll.set_offset(point(from + (to - from) * share, y));
                        cx.notify();
                    }
                    row.turn == turn
                });
                if !moved.unwrap_or(false) {
                    return;
                }
                timer.timer(Duration::from_millis(16)).await;
            }
        })
        .detach();
}

impl RenderOnce for AttachmentGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let row = window.use_keyed_state(self.id.clone(), cx, |_, _| Row::default());
        let rtl = rtl(cx);
        let behind = self.fade.unwrap_or(cx.theme().color.background);
        let scroll = row.read(cx).scroll.clone();
        if rtl {
            // A reversed row could not scroll to what hangs out on the left.
            self.children.reverse();
            if !row.read(cx).placed {
                row.update(cx, |row, _| row.placed = true);
                scroll.scroll_to_item(self.children.len().saturating_sub(1));
            }
        }
        let (now, end) = (-scroll.offset().x, scroll.max_offset().x);
        let most = (scroll.bounds().size.width * 0.12).min(px(40.));
        // The fade grows with the first 96 points.
        let fade = |hidden: Pixels, left: bool| {
            let width = most * (hidden / px(96.)).clamp(0., 1.);
            let colors = linear_gradient(
                if left { 90. } else { 270. },
                linear_color_stop(behind, 0.),
                linear_color_stop(behind.opacity(0.), 1.),
            );
            let el = div().absolute().top_0().bottom_0().w(width).bg(colors);
            (width > px(0.5)).then(|| if left { el.left_0() } else { el.right_0() })
        };
        let fades = [fade(now, true), fade(end - now, false)];
        div()
            .relative()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .id(self.id)
                    .flex()
                    .w_full()
                    .gap(px(12.))
                    .py(px(4.))
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&scroll)
                    .on_scroll(move |event, window, cx| {
                        if event.delta.pixel_delta(px(20.)).x != px(0.) {
                            settle(&row, rtl, window, cx)
                        }
                    })
                    .children(self.children),
            )
            .children(fades.into_iter().flatten())
    }
}
