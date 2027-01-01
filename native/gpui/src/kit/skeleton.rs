//! Shapes that stand in for content while it loads. All of them pulse together.
use super::*;
use gpui::{
    Animation, AnimationExt, App, ElementId, IntoElement, Pixels, RenderOnce, StyleRefinement,
    Styled, Window, div, prelude::*, px,
};
use gpui_base::{Easing, StyledExt};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Box,
    Line,
    Round,
}

/// Give it a size with `w()`, `h()` or `size()`.
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    shape: Shape,
    radius: Option<Pixels>,
    style: StyleRefinement,
}

pub fn skeleton(id: impl Into<ElementId>) -> Skeleton {
    Skeleton {
        id: id.into(),
        shape: Shape::Box,
        radius: None,
        style: Default::default(),
    }
}

impl Skeleton {
    /// Stands for a line of text. It has round ends in the Swift look.
    pub fn line(mut self) -> Self {
        self.shape = Shape::Line;
        self
    }
    pub fn round(mut self) -> Self {
        self.shape = Shape::Round;
        self
    }
    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = Some(radius);
        self
    }
}
impl Styled for Skeleton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Opacity for a point in the cycle. Each half has the easing of its own, as in CSS.
fn pulse(theme: &Theme) -> Animation {
    let (half, low, ease) = theme.pick(
        (700, 0.45, Easing::cubic_bezier(0.42, 0., 0.58, 1.)),
        (1000, 0.5, Easing::cubic_bezier(0.4, 0., 0.6, 1.)),
    );
    let ease = ease.unwrap();
    Animation::new(Duration::from_millis(half * 2))
        .repeat_synced()
        // A slow fade looks the same at 30 frames and costs half as much.
        .with_max_fps(30.)
        .with_easing(move |at| {
            let away = 1. - (at * 2. - 1.).abs();
            let there = if at < 0.5 {
                ease.sample(away)
            } else {
                1. - ease.sample(1. - away)
            };
            1. - (1. - low) * there
        })
}

impl RenderOnce for Skeleton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let full = px(9999.);
        let radius = self.radius.unwrap_or(match self.shape {
            Shape::Box => t.pick(px(6.5), t.radius.md),
            Shape::Line => t.pick(full, t.radius.md),
            Shape::Round => full,
        });
        let shape = plate(radius).bg(t.pick(t.color.control, t.color.accent));
        div()
            .relative()
            .flex_none()
            .refine_style(&self.style)
            .child(shape)
            .with_animation(self.id, pulse(t), |el, opacity| el.opacity(opacity))
    }
}

/// A row of the result list while it loads: a tile and two lines.
pub fn skeleton_row(row: usize) -> Slot {
    let part = move |name: &'static str| skeleton((name, row));
    slot(move |el, t| {
        let lines = div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .child(
                part("title")
                    .line()
                    .w(px(190. + (row * 67 % 130) as f32))
                    .h(px(t.pick(9., 12.))),
            )
            .child(part("details").line().w(px(120.)).h(px(t.pick(7., 10.))));
        el.flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(50.))
            .px(px(10.))
            .child(part("tile").size(px(28.)))
            .child(lines)
    })
}
