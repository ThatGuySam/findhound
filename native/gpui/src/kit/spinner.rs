//! Something is happening: a turning circle, or the macOS wheel with fading spokes.
use super::*;
use gpui::{
    Animation, AnimationExt, App, ElementId, Hsla, IntoElement, Pixels, RenderOnce, SharedString,
    Transformation, Window, canvas, div, percentage, point, prelude::*, px, size,
};
use std::time::Duration;

#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    name: SharedString,
    size: Option<Pixels>,
    color: Option<Hsla>,
}

pub fn spinner() -> Spinner {
    Spinner {
        id: "spinner".into(),
        name: "Loading".into(),
        size: None,
        color: None,
    }
}

impl Spinner {
    /// Needed when two spinners have the same parent.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }
    /// 16 unless set.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
    /// The color of the text around it unless set.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

const SPOKES: usize = 8;

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let side = self.size.unwrap_or(px(16.));
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        let turn = Animation::new(Duration::from_millis(t.pick(800, 1000))).repeat();
        let base = div()
            .id(self.id)
            .flex_none()
            .size(side)
            .role(gpui::Role::Status)
            .aria_label(self.name);
        if !t.swift() {
            let icon = Icon::LoaderCircle.draw(side, color);
            return base.child(icon.with_animation("turn", turn, |icon, at| {
                icon.with_transformation(Transformation::rotate(percentage(at)))
            }));
        }
        base.child(
            div()
                .size_full()
                .with_animation("turn", turn, move |el, at| {
                    el.child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let center = bounds.center();
                                let unit = bounds.size.width / 16.;
                                let spoke = gpui::Bounds::new(
                                    center + point(unit * -0.95, unit * -7.4),
                                    size(unit * 1.9, unit * 4.4),
                                );
                                for i in 0..SPOKES {
                                    // The brightest spoke leads and the others fade behind it.
                                    let behind = (at - i as f32 / SPOKES as f32).rem_euclid(1.);
                                    let share = 0.2 + 0.6 * (1. - behind).powf(1.6);
                                    spin(spoke, center, i, color.opacity(share), window);
                                }
                            },
                        )
                        .size_full(),
                    )
                }),
        )
    }
}

fn spin(
    spoke: gpui::Bounds<Pixels>,
    center: gpui::Point<Pixels>,
    i: usize,
    color: Hsla,
    window: &mut Window,
) {
    let angle = std::f32::consts::TAU * i as f32 / SPOKES as f32;
    let (sin, cos) = angle.sin_cos();
    let width = spoke.size.width;
    let x = spoke.center().x - center.x;
    let at = |y: Pixels| {
        let y = y - center.y;
        center + point(x * cos - y * sin, x * sin + y * cos)
    };
    let (from, to) = (
        at(spoke.top() + width / 2.),
        at(spoke.bottom() - width / 2.),
    );
    let round = point(width / 2., width / 2.);
    let side = point(width / 2. * cos, width / 2. * sin);
    let mut path = gpui::PathBuilder::fill();
    path.move_to(from - side);
    path.arc_to(round, px(0.), false, true, from + side);
    path.line_to(to + side);
    path.arc_to(round, px(0.), false, true, to - side);
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
