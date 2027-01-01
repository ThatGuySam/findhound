//! The painted shape behind a component: background, border, shadow and focus ring.
//!
//! macOS draws continuous corners, which GPUI's own rounded boxes can't. In the Swift look
//! a plate traces that curve itself. In the shadcn look it is a plain rounded box, as in CSS.
use super::theme::{Shadow, Themed, clear};
use gpui::{
    App, BorderStyle, Bounds, BoxShadow, ContentMask, Corners, Edges, Hsla, IntoElement,
    PathBuilder, Pixels, Point, RenderOnce, Styled, Window, canvas, point, px, quad, size,
};

/// Fills its parent, which must be `relative()`. Make it the first child.
#[derive(Clone, IntoElement)]
pub struct Plate {
    radius: Corners<Pixels>,
    background: Hsla,
    border: Hsla,
    width: Edges<Pixels>,
    dashed: bool,
    shadow: Shadow,
    ring: Option<(Hsla, Pixels)>,
    scale: f32,
    from: Point<f32>,
}

pub fn plate(radius: impl Into<Corners<Pixels>>) -> Plate {
    Plate {
        radius: radius.into(),
        background: clear(),
        border: clear(),
        width: Edges::all(px(1.)),
        dashed: false,
        shadow: Shadow::None,
        ring: None,
        scale: 1.,
        from: point(0.5, 0.5),
    }
}

impl Plate {
    pub fn bg(mut self, color: Hsla) -> Self {
        self.background = color;
        self
    }
    pub fn corners(mut self, radius: Corners<Pixels>) -> Self {
        self.radius = radius;
        self
    }
    /// A 1 wide line inside the edge, like CSS with border-box.
    pub fn border(mut self, color: Hsla) -> Self {
        self.border = color;
        self
    }
    /// Which sides have the line and how wide it is. Joined controls leave one out.
    pub fn border_widths(mut self, width: Edges<Pixels>) -> Self {
        self.width = width;
        self
    }
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }
    pub fn shadow(mut self, step: Shadow) -> Self {
        self.shadow = step;
        self
    }
    /// A solid band around the outside. See [`super::feel::ring`] for the focus ring.
    pub fn ring(mut self, color: Hsla, width: Pixels) -> Self {
        self.ring = Some((color, width));
        self
    }
    /// Draw smaller or larger around the center. GPUI can't scale a component, so a menu
    /// that opens grows only its plate while the text fades in.
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }
    /// The point that stays put while it scales: 0, 0 is the top left and 1, 1 the bottom
    /// right.
    pub fn scale_from(mut self, from: Point<f32>) -> Self {
        self.from = from;
        self
    }
}

impl RenderOnce for Plate {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let shadow = theme.shadow(self.shadow);
        let smooth = theme.swift();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| self.paint(bounds, &shadow, smooth, window),
        )
        .absolute()
        .inset_0()
    }
}

impl Plate {
    /// Draw it from a canvas, where the place is only known after layout.
    pub fn paint_at(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &App) {
        let theme = cx.theme();
        let shadow = theme.shadow(self.shadow);
        self.paint(bounds, &shadow, theme.swift(), window);
    }

    fn paint(
        &self,
        bounds: Bounds<Pixels>,
        shadow: &[BoxShadow],
        smooth: bool,
        window: &mut Window,
    ) {
        let bounds = if self.scale == 1. {
            bounds
        } else {
            let (w, h) = (bounds.size.width, bounds.size.height);
            Bounds::new(
                bounds.origin
                    + point(
                        w * (1. - self.scale) * self.from.x,
                        h * (1. - self.scale) * self.from.y,
                    ),
                size(w * self.scale, h * self.scale),
            )
        };
        let most = bounds.size.width.min(bounds.size.height) / 2.;
        let radius = self.radius.map(|r| (*r).min(most));
        if !shadow.is_empty() {
            window.paint_drop_shadows(bounds, radius, shadow);
        }
        if let Some((color, width)) = self.ring {
            // A border on a larger box, so nothing shows through a see-through plate.
            window.paint_quad(quad(
                bounds.dilate(width),
                radius.map(|r| if *r > px(0.) { *r + width } else { px(0.) }),
                clear(),
                width,
                color,
                BorderStyle::Solid,
            ));
        }
        // The sides where a joined control leaves out its border have square corners.
        let (none, one) = (px(0.), px(1.));
        let open = |side: Pixels, a: Pixels, b: Pixels| side == none && a == none && b == none;
        let w = &self.width;
        let gone = Edges {
            top: open(w.top, radius.top_left, radius.top_right),
            right: open(w.right, radius.top_right, radius.bottom_right),
            bottom: open(w.bottom, radius.bottom_left, radius.bottom_right),
            left: open(w.left, radius.top_left, radius.bottom_left),
        };
        let whole = (w.top == one || gone.top)
            && (w.right == one || gone.right)
            && (w.bottom == one || gone.bottom)
            && (w.left == one || gone.left);
        // A full circle or capsule is the same in both looks.
        let round = radius == Corners::all(most);
        if smooth && whole && !round && !self.dashed && radius != Corners::all(px(0.)) {
            if self.background.a > 0. {
                let path = continuous(PathBuilder::fill(), bounds, radius);
                if let Ok(path) = path.build() {
                    window.paint_path(path, self.background);
                }
            }
            if self.border.a > 0. {
                let half = px(0.5);
                let radius = radius.map(|r| (*r - half).max(px(0.)));
                // A missing side is drawn too, but outside of what can be seen.
                let inset = |gone: bool| if gone { px(-2.) } else { half };
                let line = Bounds::from_corners(
                    bounds.origin + point(inset(gone.left), inset(gone.top)),
                    bounds.bottom_right() - point(inset(gone.right), inset(gone.bottom)),
                );
                let path = continuous(PathBuilder::stroke(px(1.)), line, radius);
                if let Ok(path) = path.build() {
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        window.paint_path(path, self.border)
                    });
                }
            }
            return;
        }
        window.paint_quad(quad(
            bounds,
            radius,
            self.background,
            if self.border.a > 0. {
                self.width
            } else {
                Edges::default()
            },
            self.border,
            if self.dashed {
                BorderStyle::Dashed
            } else {
                BorderStyle::Solid
            },
        ));
    }
}

/// The corner macOS and iOS use: three curves that start 1.53 radii before the corner.
/// The numbers are the well-known measurements of UIBezierPath's rounded rectangle.
fn continuous(mut path: PathBuilder, b: Bounds<Pixels>, r: Corners<Pixels>) -> PathBuilder {
    // Along the edge and away from it, in radii. Each triple is two controls and an end.
    const CURVE: [[(f32, f32); 3]; 3] = [
        [(1.08849, 0.), (0.86841, 0.), (0.66993, 0.06549)],
        [(0.37282, 0.16906), (0.16906, 0.37282), (0.07491, 0.63149)],
        [(0., 0.86841), (0., 1.08849), (0., REACH)],
    ];
    const REACH: f32 = 1.52866;
    let (w, h) = (b.size.width, b.size.height);
    let (left, top) = (b.origin.x, b.origin.y);
    let (right, bottom) = (left + w, top + h);
    let one = |v: f32| px(v);
    // Each corner: its point, its radius, the way in and the way out, clockwise.
    let corners = [
        (point(right, top), r.top_right, (-1., 0.), (0., 1.)),
        (point(right, bottom), r.bottom_right, (0., -1.), (-1., 0.)),
        (point(left, bottom), r.bottom_left, (1., 0.), (0., -1.)),
        (point(left, top), r.top_left, (0., 1.), (1., 0.)),
    ];
    let half = w.min(h) / 2.;
    for (i, (corner, radius, back, on)) in corners.into_iter().enumerate() {
        // Small boxes have less room, so the curve gets tighter there.
        let reach = (f32::from(radius) * REACH).min(f32::from(half));
        let unit = reach / REACH;
        let at = |along: f32, away: f32| -> Point<Pixels> {
            corner
                + point(
                    one((back.0 * along + on.0 * away) * unit),
                    one((back.1 * along + on.1 * away) * unit),
                )
        };
        let start = at(REACH, 0.);
        if i == 0 {
            path.move_to(start);
        } else {
            path.line_to(start);
        }
        if unit > 0. {
            for [a, b, end] in CURVE {
                path.cubic_bezier_to(at(end.0, end.1), at(a.0, a.1), at(b.0, b.1));
            }
        }
    }
    path.close();
    path
}
