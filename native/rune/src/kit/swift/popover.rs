use super::*;
use rune::{BackdropBlur, Cx, HelpLook, LineCap, Shape, Side, Transition, col, el};

/// What menus are drawn on: it blurs what lies under it, with a hairline and a soft shadow.
pub fn surface(e: El, t: &Theme, radius: f32) -> El {
    let (tint, edge) = if t.dark {
        (rgb(0x2a2a2a).alpha(0.8), Color::WHITE.alpha(0.17))
    } else {
        (rgb(0xf6f6f6).alpha(0.82), Color::BLACK.alpha(0.13))
    };
    lifted(soft(e, radius).fill(tint).border(0.5, edge), t).backdrop_blur(BackdropBlur::new(24.).saturate(1.8))
}
/// The same without see-through, for popovers, alerts and sheets.
pub fn solid(e: El, t: &Theme, radius: f32) -> El {
    lifted(soft(e, radius).fill(paper(t)).border(0.5, edge(t)), t)
}
fn paper(t: &Theme) -> Color {
    rgb(if t.dark { 0x2f2f2f } else { 0xf4f4f4 })
}
fn edge(t: &Theme) -> Color {
    if t.dark { Color::WHITE.alpha(0.17) } else { Color::BLACK.alpha(0.15) }
}
fn lifted(e: El, t: &Theme) -> El {
    // macOS rings dark surfaces in black, so they end somewhere on a dark window.
    let ring = if t.dark { shade(0., 0., 0.5, 0.6) } else { shade(0., 1.5, 0., 0.08) };
    e.box_shadow(ring).box_shadow(shade(8., 24., 0., if t.dark { 0.42 } else { 0.2 }))
}

/// The macOS tooltip for `cx.help_look`. It shows after 250 ms, or at once when the pointer
/// goes on to the next button.
pub fn tooltip(t: &Theme) -> HelpLook {
    let (fill, edge) = if t.dark {
        (rgb(0x2d2d2d), Color::WHITE.alpha(0.16))
    } else {
        (rgb(0xf0f0f0), Color::BLACK.alpha(0.16))
    };
    HelpLook::system(t.dark)
        .fill(fill)
        .ink(t.primary)
        .ring(0.5, edge)
        .radius(3.)
        .padding(5., 2.5)
        .font(font(11., 14., 400.))
        .max_width(Some(260.))
        .gap(6.)
        .margin(4.)
        .delay(0.25)
        .skip_delay(0.3)
        .on_focus(false)
        .fade(0., 0.12, 1.)
        .shadows([shade(1., 4., 0., if t.dark { 0.4 } else { 0.16 })])
}

const ARROW: [f32; 2] = [28., 12.];
const ROUND: f32 = 10.;

pub struct Popover {
    key: String,
    open: bool,
    side: Side,
    width: Option<f32>,
    pad: f32,
    trigger: Option<El>,
    content: Option<El>,
    label: Option<String>,
    close: Option<rune::TxHandler>,
}
/// A box with an arrow that points at its trigger. A press outside or Escape closes it.
pub fn popover(key: impl Into<String>, open: bool) -> Popover {
    Popover {
        key: key.into(),
        open,
        side: Side::Bottom,
        width: None,
        pad: 16.,
        trigger: None,
        content: None,
        label: None,
        close: None,
    }
}
impl Popover {
    /// The side of the trigger it opens on. It takes the other one when there is no room.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    /// Around the content, 16 unless set.
    pub fn padding(mut self, p: f32) -> Self {
        self.pad = p;
        self
    }
    /// What opens it. Its own press handler sets `open`.
    pub fn trigger(mut self, e: El) -> Self {
        self.trigger = Some(e);
        self
    }
    pub fn content(mut self, e: El) -> Self {
        self.content = Some(e);
        self
    }
    /// What screen readers call it.
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(rune::TxHandler::new(f));
        self
    }
    /// Returns the trigger. `cx` tells where it is, so the arrow meets its middle.
    pub fn build<S: 'static>(self, t: &Theme, cx: &mut Cx<S>, layer: &mut Vec<El>) -> El {
        let place = match self.side {
            Side::Top => head::Placement::Top,
            Side::Bottom => head::Placement::Bottom,
            Side::Left => head::Placement::Left,
            Side::Right => head::Placement::Right,
        };
        let mut pop = head::Popover::new(self.key.clone()).open(self.open).placement(place).gap(ARROW[1]);
        if let Some(e) = self.trigger {
            pop = pop.trigger(e);
        }
        if let Some(l) = self.label {
            pop = pop.label(l);
        }
        if let Some(f) = self.close {
            pop = pop.on_close_handler(f);
        }
        if self.open {
            let panel = head::content_key(&self.key);
            let side = cx.anchor_placement(&panel).map_or(self.side, |p| p.0);
            let across = matches!(side, Side::Top | Side::Bottom);
            let span = |r: [f32; 4]| if across { (r[0], r[2]) } else { (r[1], r[3]) };
            let own = cx.layout(&panel).map(span);
            let target = cx.layout(&head::trigger_key(&self.key)).map(span);
            let mut e = solid(col(), t, ROUND).padding(self.pad);
            if let Some(w) = self.width {
                e = e.w(w);
            }
            if let Some(c) = self.content {
                e = e.child(c);
            }
            if let (Some((at, len)), Some((to, wide))) = (own, target) {
                let room = ARROW[0] / 2. + ROUND;
                let mid = (to + wide / 2. - at).clamp(room.min(len / 2.), (len - room).max(len / 2.));
                e = e.child(arrow(side, mid, t));
            }
            let from = match side {
                Side::Top => rune::Vec2::new(0.5, 1.),
                Side::Bottom => rune::Vec2::new(0.5, 0.),
                Side::Left => rune::Vec2::new(1., 0.5),
                Side::Right => rune::Vec2::new(0., 0.5),
            };
            let show = Transition::asymmetric(Transition::scale_anchor(0.95, from), Transition::opacity());
            pop = pop.content(e).transition(show);
            pop = pop.wrap_anchored(|e| e.transition_motion(FADE, bezier(0.2, 0.4, 0., 1., 1.)));
        }
        pop.build(layer)
    }
}
/// The arrow on the edge that faces the trigger, `mid` along it.
fn arrow(side: Side, mid: f32, t: &Theme) -> El {
    let [w, h] = ARROW;
    // Rounded where it leaves the edge and at its tip, like NSPopover's.
    let at = |i: usize| {
        let x = i as f32 / 32.;
        let up = 0.5 - 0.5 * (std::f32::consts::TAU * x).cos();
        [x * w, h - (h - 1.) * up.powf(1.25)]
    };
    // Upright for the bottom side, then turned.
    let turn = |[x, y]: [f32; 2]| match side {
        Side::Bottom => [x, y],
        Side::Top => [w - x, h + 1. - y],
        Side::Right => [y, w - x],
        Side::Left => [h + 1. - y, x],
    };
    let line: Vec<_> = (0..=32).map(at).collect();
    let mut body = line.clone();
    body.extend([[w, h + 1.], [0., h + 1.]]);
    let body: Vec<_> = body.into_iter().map(turn).collect();
    let line: Vec<_> = line.into_iter().map(turn).collect();
    let face = Shape::new().fill(body, paper(t)).stroke_with(line, false, 0.5, LineCap::Butt, edge(t));
    let e = el().key("arrow").a11y_hidden().shape(face);
    match side {
        Side::Bottom => e.w(w).h(h + 1.).absolute(mid - w / 2., -h),
        Side::Top => e.w(w).h(h + 1.).absolute(mid - w / 2., 0.).top_frac(1.).offset(0., -1.),
        Side::Right => e.w(h + 1.).h(w).absolute(-h, mid - w / 2.),
        Side::Left => e.w(h + 1.).h(w).absolute(0., mid - w / 2.).left_frac(1.).offset(-1., 0.),
    }
}
