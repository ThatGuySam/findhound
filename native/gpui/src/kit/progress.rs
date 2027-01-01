//! How far something is, or that it is running when nobody knows how far.
use super::*;
use gpui::{
    Animation, AnimationExt, App, Bounds, ContentMask, ElementId, Hsla, IntoElement, Pixels,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, canvas, div, fill, point,
    prelude::*, px, size,
};
use gpui_base::{Easing, StyledExt};
use std::time::Duration;

#[derive(IntoElement)]
pub struct Progress {
    id: ElementId,
    value: Option<f32>,
    name: SharedString,
    color: Option<Hsla>,
    style: StyleRefinement,
}

/// From 0 to 100. None when it is not known.
pub fn progress(id: impl Into<ElementId>, value: impl Into<Option<f32>>) -> Progress {
    Progress {
        id: id.into(),
        value: value.into(),
        name: "Progress".into(),
        color: None,
        style: Default::default(),
    }
}

impl Progress {
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}
impl Styled for Progress {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The bar from one share of the width to another.
fn bar(from: f32, to: f32, color: Hsla, round: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |all, _, window, _| {
            let (w, h) = (all.size.width, all.size.height);
            let radius = h / 2.;
            let (left, mut right) = (w * from.max(0.), w * to.min(1.));
            if right <= left {
                return;
            }
            if round {
                // macOS rounds both ends of the bar, and never draws less than a dot.
                right = right.max(h);
                let left = left.min(right - h);
                let part = Bounds::new(all.origin + point(left, px(0.)), size(right - left, h));
                window.paint_quad(fill(part, color).corner_radii(radius));
                return;
            }
            // On the web the track cuts off a bar with square ends.
            let bounds = Bounds::new(all.origin + point(left, px(0.)), size(right - left, h));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                window.paint_quad(fill(all, color).corner_radii(radius))
            })
        },
    )
    .absolute()
    .inset_0()
}

impl RenderOnce for Progress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let color = self.color.unwrap_or(t.color.primary);
        let track = t.pick(t.color.control, color.opacity(0.2));
        let height: Pixels = px(t.pick(6., 8.));
        let round = t.swift();
        let base = div()
            .id(self.id.clone())
            .role(gpui::Role::ProgressIndicator)
            .aria_label(self.name)
            .relative()
            .w_full()
            .h(height)
            .flex_none()
            .refine_style(&self.style)
            .child(plate(px(999.)).bg(track));
        if let Some(value) = self.value {
            let value = value.clamp(0., 100.);
            let share = toward(self.id, "bar", value / 100., t.quick(), window, cx);
            return base
                .aria_numeric_value(value as f64)
                .aria_min_numeric_value(0.)
                .aria_max_numeric_value(100.)
                .child(bar(0., share, color, round));
        }
        if still(cx) {
            return base.child(bar(0., 1., color.opacity(0.4), round));
        }
        let ease = Easing::cubic_bezier(0.45, 0., 0.55, 1.).unwrap();
        let run = Animation::new(Duration::from_millis(1400)).repeat();
        base.child(
            div()
                .absolute()
                .inset_0()
                .with_animation("run", run, move |el, at| {
                    // The front leaves first and the back catches up at the end.
                    let front = ease.sample((at / 0.75).min(1.));
                    let back = ease.sample(((at - 0.25) / 0.75).max(0.));
                    el.child(bar(back, front, color, round))
                }),
        )
    }
}
