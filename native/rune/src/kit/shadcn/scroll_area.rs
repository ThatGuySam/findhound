use super::*;
use rune::{Live, Orientation, Phase, ScrollPos, ScrollSpec, Tx, el};
use rune_headless::{self as head, scroll_bar as bar};
use std::{cell::Cell, rc::Rc, time::Duration};

/// When the bars show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Show {
    /// While the pointer is over the area, and 600 ms after.
    #[default]
    Hover,
    /// While it scrolls, and 600 ms after.
    Scroll,
    /// Whenever there is more than fits.
    Always,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axes {
    #[default]
    Vertical,
    Horizontal,
    Both,
}
/// Where an area is scrolled to. Keep one per area in the app's state.
#[derive(Clone)]
pub struct Scroller(Rc<Bars>);
struct Bars {
    pos: Cell<ScrollPos>,
    over: Cell<bool>,
    seen: Cell<bool>,
    strip: [Live<[f32; 4]>; 2],
    thumb: [Live<[f32; 4]>; 2],
    shown: Live<f32>,
}
impl Default for Scroller {
    fn default() -> Self {
        let zero = || [Live::new([0.; 4]), Live::new([0.; 4])];
        Self(Rc::new(Bars {
            pos: Cell::default(),
            over: Cell::default(),
            seen: Cell::default(),
            strip: zero(),
            thumb: zero(),
            shown: Live::new(0.),
        }))
    }
}
const WIDE: f32 = 10.;
const HIDE: Duration = Duration::from_millis(600);
impl Bars {
    fn overflows(&self, axis: usize) -> bool {
        self.pos.get().max[axis] > 0.5
    }
    /// The bar's length, less the corner where two meet.
    fn track(&self, axis: usize) -> f32 {
        let corner = if self.overflows(1 - axis) { WIDE } else { 0. };
        (self.pos.get().viewport[axis] - corner - 2.).max(0.)
    }
    fn lay(&self, axes: Axes) {
        let pos = self.pos.get();
        for axis in 0..2 {
            let used = axes == Axes::Both || (axes == Axes::Vertical) == (axis == 1);
            if !used || !self.overflows(axis) {
                self.strip[axis].set([0.; 4]);
                self.thumb[axis].set([0.; 4]);
                continue;
            }
            let track = self.track(axis);
            let g = bar::thumb_along(pos, track, 18., axis, 0.);
            // One clear point at the inner side and one around make the thumb 7 wide.
            let side = pos.viewport[1 - axis] - WIDE;
            let (strip, thumb) = if axis == 1 {
                ([side, 0., WIDE, track + 2.], [2., 1. + g.offset, 7., g.length])
            } else {
                ([0., side, track + 2., WIDE], [1. + g.offset, 2., g.length, 7.])
            };
            self.strip[axis].set(strip);
            self.thumb[axis].set(thumb);
        }
    }
}
/// An area that scrolls with thin bars over its content. Give what `build` returns a size.
pub struct ScrollArea {
    key: String,
    state: Scroller,
    axes: Axes,
    show: Show,
    radius: f32,
    label: Option<String>,
    child: El,
}
/// `key` must be unique in the window.
pub fn scroll_area(key: impl Into<String>, state: &Scroller, child: El) -> ScrollArea {
    ScrollArea {
        key: key.into(),
        state: state.clone(),
        axes: Axes::Vertical,
        show: Show::Hover,
        radius: 0.,
        label: None,
        child,
    }
}
impl ScrollArea {
    pub fn axes(mut self, a: Axes) -> Self {
        self.axes = a;
        self
    }
    pub fn show(mut self, s: Show) -> Self {
        self.show = s;
        self
    }
    /// Rounds the corners of the content and of the focus ring.
    pub fn radius(mut self, points: f32) -> Self {
        self.radius = points;
        self
    }
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (axes, show) = (self.axes, self.show);
        let bars = self.state.0;
        bars.shown.set(if show == Show::Always || bars.over.get() { 1. } else { 0. });
        let port = el().items_start().key(self.key.clone()).w_full().h_full().child(self.child);
        let port = match axes {
            Axes::Vertical => port.scroll(ScrollSpec { stick_bottom: false }),
            Axes::Horizontal => port.scroll_x(),
            Axes::Both => port.scroll_xy(),
        };
        let (moved, ring) = (bars.clone(), t.ring.alpha(0.5));
        let mut port = port.focusable(true).focus_ring(3., 0., ring).on_scroll_offset(move |pos| {
            let was = moved.pos.replace(pos);
            moved.lay(axes);
            let scrolled = moved.seen.replace(true) && was.offset != pos.offset;
            if show == Show::Scroll && scrolled {
                moved.shown.pulse(1., 0., HIDE);
            }
        });
        if let Some(l) = self.label {
            port = port.role("region").label(l);
        }
        let over = bars.clone();
        let mut e = el().w_full().h_full().radius(self.radius).child(port.radius(self.radius));
        if self.radius > 0. {
            e = e.clip_rounded(self.radius);
        }
        if show == Show::Hover {
            e = e.hover_delays(Duration::ZERO, HIDE).on_hover_change_any(move |on, tx| {
                tx.live_only();
                over.over.set(on);
                over.shown.set(if on { 1. } else { 0. });
            });
        }
        for axis in 0..2 {
            let (b, key) = (bars.clone(), self.key.clone());
            let thumb = el().absolute(0., 0.).live_rect(&bars.thumb[axis]).radius(radius::FULL).fill(t.border);
            let strip = el().key(["across", "down"][axis]).absolute(0., 0.).live_rect(&bars.strip[axis]);
            let way = [Orientation::Horizontal, Orientation::Vertical][axis];
            let strip = strip
                .live_opacity(&bars.shown)
                .a11y_hidden()
                .orientation(way)
                .wheel_scrolls(self.key.clone())
                .on_drag_any(move |d, tx| drag(&b, &key, axis, d, tx))
                .child(thumb);
            e = e.child(strip);
        }
        e
    }
}
/// Holds the thumb where it was caught. A press beside it centers it there first.
fn drag(b: &Bars, key: &str, axis: usize, d: &mut rune::Drag, tx: &mut Tx) {
    tx.live_only();
    let (pos, track) = (b.pos.get(), b.track(axis));
    let at = [d.x, d.y][axis] - 1.;
    if d.phase == Phase::Down {
        let g = bar::thumb_along(pos, track, 18., axis, 0.);
        d.data = if g.contains(at) { at - g.offset } else { g.length / 2. };
    }
    if d.phase != Phase::Up {
        let to = bar::offset_along(pos, track, at - d.data, 18., axis, 0.);
        let [x, y] = if axis == 1 { [pos.offset[0], to] } else { [to, pos.offset[1]] };
        tx.scroll_to_instant(key, x, y);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    fn view(s: &Scroller, _: &mut Cx<Scroller>) -> El {
        let area = scroll_area("s", s, el().w(50.).h(400.)).build(&Theme::new(false));
        el().size(100., 102.).child(area)
    }
    #[test]
    fn the_thumb_shows_under_the_pointer_and_drags_the_content() {
        let mut rt = Runtime::new(Scroller::default(), view, (100., 102.), Env::new(true, 1.));
        rt.frame(0.05);
        rt.frame(0.05);
        assert_eq!(rt.state.0.shown.get(), 0.);
        rt.pointer_move(95., 10.);
        rt.frame(0.05);
        assert_eq!(rt.state.0.shown.get(), 1.);
        rt.pointer_down(95., 10.);
        rt.frame(0.05);
        assert_eq!(rt.state.0.pos.get().offset[1], 0., "a press on the thumb moves nothing");
        rt.pointer_move(95., 500.);
        rt.frame(0.05);
        rt.frame(0.05);
        let pos = rt.state.0.pos.get();
        assert!(pos.max[1] > 290. && pos.offset[1] == pos.max[1], "{:?} of {:?}", pos.offset, pos.max);
        rt.pointer_up(95., 500.);
    }
}
