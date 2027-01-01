use super::*;
use rune::{Cursor, Orientation, Phase, Tx, col, el, row};
use rune_headless::{DragDirection, SplitKeyAxis, SplitKeyConfig, SplitKeyOutcome, step_split_key};
use std::rc::Rc;

/// How the room is split between panels, as parts of 1. Keep one per group in the app's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    pub sizes: Vec<f32>,
    from: Vec<f32>,
    span: f32,
}
impl Split {
    pub fn new(sizes: &[f32]) -> Self {
        Self { sizes: sizes.to_vec(), from: vec![], span: 0. }
    }
}
/// Content with the least and most it may take, as parts of 1.
pub struct Panel {
    content: El,
    min: f32,
    max: f32,
}
pub fn panel(content: El) -> Panel {
    Panel { content, min: 0., max: 1. }
}
impl Panel {
    pub fn min(mut self, part: f32) -> Self {
        self.min = part;
        self
    }
    pub fn max(mut self, part: f32) -> Self {
        self.max = part;
        self
    }
}
type Lens<S> = Rc<dyn Fn(&mut S) -> &mut Split>;
/// Panels side by side with handles to drag. Arrow keys move a focused handle by 5%, Home and
/// End as far as it goes.
pub struct Resizable<S> {
    key: String,
    split: Split,
    lens: Lens<S>,
    panels: Vec<Panel>,
    vertical: bool,
    grip: bool,
}
/// `lens` finds the same [`Split`] in the app's state.
pub fn resizable<S: 'static>(
    key: impl Into<String>,
    split: &Split,
    lens: impl Fn(&mut S) -> &mut Split + 'static,
) -> Resizable<S> {
    let (key, split, lens) = (key.into(), split.clone(), Rc::new(lens));
    Resizable { key, split, lens, panels: vec![], vertical: false, grip: false }
}
impl<S: 'static> Resizable<S> {
    /// As many as the split has sizes.
    pub fn panel(mut self, p: Panel) -> Self {
        self.panels.push(p);
        self
    }
    /// Stacks the panels.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// Shows a grip on each handle.
    pub fn grip(mut self) -> Self {
        self.grip = true;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let down = self.vertical;
        let limits: Rc<[(f32, f32)]> = self.panels.iter().map(|p| (p.min, p.max)).collect();
        let lens = self.lens;
        let mut e = if down { col() } else { row() }.w_full().h_full().items_stretch();
        let many = self.panels.len();
        for (i, p) in self.panels.into_iter().enumerate() {
            let size = self.split.sizes.get(i).copied().unwrap_or(0.).max(0.0001);
            let content = p.content.w_full().h_full().min_w(0.).min_h(0.);
            let slot = el().key(format!("panel-{i}")).grow(size).min_w(0.).min_h(0.);
            let slot = if down { slot.w_full().clip_y() } else { slot.h_full().clip_x() };
            e = e.child(slot.child(content));
            if i + 1 < many {
                let parts = (&self.split.sizes[..], &limits, i);
                e = e.child(handle(&self.key, parts, lens.clone(), down, self.grip, t));
            }
        }
        let gaps = many.saturating_sub(1) as f32;
        e.key(self.key).on_layout_tx(move |s: &mut S, r: [f32; 4], tx: &mut Tx| {
            tx.live_only();
            lens(s).span = if down { r[3] } else { r[2] } - gaps;
        })
    }
}
fn handle<S: 'static>(
    group: &str,
    (sizes, limits, i): (&[f32], &Rc<[(f32, f32)]>, usize),
    lens: Lens<S>,
    down: bool,
    grip: bool,
    t: &Theme,
) -> El {
    let before: f32 = sizes[..=i.min(sizes.len() - 1)].iter().sum();
    let (least, most) = reach(sizes, limits, i);
    let way = if down { Orientation::Horizontal } else { Orientation::Vertical };
    let mut e = el()
        .key(format!("{group}-handle-{i}"))
        .center()
        .fill(t.border)
        .role("separator")
        .orientation(way)
        .label("Resize")
        .range_value(before as f64, (before + least) as f64, (before + most) as f64)
        .cursor(if down { Cursor::ResizeRow } else { Cursor::ResizeColumn })
        .focusable(true)
        .focus_ring(1., 1., t.ring)
        .paint_order(1);
    e = if down { e.h(1.).w_full().hit_slop_xy(0., 5.) } else { e.w(1.).h_full().hit_slop_xy(5., 0.) };
    if grip {
        let dots = el().size(12., 16.).center().radius(radius::XS).fill(t.border);
        // In dark the border color is see-through, so the line behind would show.
        let dots = dots.child(glyph(&lucide::GRIP_VERTICAL, 10., t.foreground)).border(1., t.border);
        let dots = el().radius(radius::XS).fill(t.background).child(dots);
        let dots = dots.absolute_frac(0.5, 0.5).offset(-6., -8.);
        e = e.child(if down { dots.rotate(std::f32::consts::FRAC_PI_2) } else { dots });
    }
    let (held, keyed, bounds) = (lens.clone(), lens, limits.clone());
    let e = e.on_drag(move |s: &mut S, d: &mut rune::Drag, tx: &mut Tx| {
        let split = held(s);
        if d.phase == Phase::Down {
            split.from = split.sizes.clone();
        }
        let travel = if down { d.dy } else { d.dx };
        if split.span > 0. && split.from.len() == split.sizes.len() {
            let by = if d.cancelled() { 0. } else { travel / split.span };
            split.sizes = moved(&split.from, &bounds, i, by);
        }
        tx.instant();
    });
    let bounds = limits.clone();
    e.on_key(move |s: &mut S, ev, tx| {
        let split = keyed(s);
        let now: f32 = split.sizes[..=i].iter().sum();
        let (least, most) = reach(&split.sizes, &bounds, i);
        let axis = if down { SplitKeyAxis::Vertical } else { SplitKeyAxis::Horizontal };
        let (lo, hi) = (now + least, now + most);
        let keys = SplitKeyConfig::new(axis, DragDirection::Forward, 0.05, 0.05, lo, hi);
        let SplitKeyOutcome::Set { value, .. } = step_split_key(now, ev, &keys.home(lo).end(hi)) else {
            return false;
        };
        split.sizes = moved(&split.sizes, &bounds, i, value - now);
        tx.instant();
        true
    })
}
/// How far the handle after panel `i` can go back (negative) and forward.
fn reach(sizes: &[f32], limits: &[(f32, f32)], i: usize) -> (f32, f32) {
    let less = |r: std::ops::Range<usize>| r.map(|k| (sizes[k] - limits[k].0).max(0.)).sum::<f32>();
    let more = |r: std::ops::Range<usize>| r.map(|k| (limits[k].1 - sizes[k]).max(0.)).sum::<f32>();
    let n = sizes.len().min(limits.len());
    (-less(0..i + 1).min(more(i + 1..n)), more(0..i + 1).min(less(i + 1..n)))
}
/// Moves the handle after panel `i`. The nearest panels change first, the next ones once those
/// are at their limit.
fn moved(sizes: &[f32], limits: &[(f32, f32)], i: usize, by: f32) -> Vec<f32> {
    let (least, most) = reach(sizes, limits, i);
    let by = by.clamp(least, most);
    let mut out = sizes.to_vec();
    let mut give = |order: &mut dyn Iterator<Item = usize>, mut left: f32| {
        for k in order {
            let to = (out[k] + left).clamp(limits[k].0, limits[k].1.max(limits[k].0));
            left -= to - out[k];
            out[k] = to;
        }
    };
    give(&mut (0..=i).rev(), by);
    give(&mut (i + 1..sizes.len()), -by);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, Runtime};
    fn near(a: &[f32], b: &[f32]) {
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.001), "{a:?} is not {b:?}");
    }
    #[test]
    fn a_panel_at_its_limit_passes_the_rest_on() {
        let limits = [(0.1, 1.), (0.2, 1.), (0.1, 1.)];
        near(&moved(&[0.4, 0.3, 0.3], &limits, 0, 0.2), &[0.6, 0.2, 0.2]);
        near(&moved(&[0.4, 0.3, 0.3], &limits, 0, 9.), &[0.7, 0.2, 0.1]);
        near(&moved(&[0.4, 0.3, 0.3], &limits, 1, -0.2), &[0.3, 0.2, 0.5]);
    }
    fn view(s: &Split, _: &mut Cx<Split>) -> El {
        let t = Theme::new(false);
        let one = || panel(el()).min(0.2);
        resizable("g", s, |s: &mut Split| s).panel(one()).panel(one()).build(&t)
    }
    #[test]
    fn a_handle_follows_the_pointer_and_the_arrow_keys() {
        let mut rt = Runtime::new(Split::new(&[0.5, 0.5]), view, (201., 100.), Env::new(true, 1.));
        rt.frame(0.05);
        rt.pointer_down(100.5, 50.);
        rt.frame(0.05);
        rt.pointer_move(120.5, 50.);
        rt.frame(0.05);
        rt.pointer_up(120.5, 50.);
        rt.frame(0.05);
        near(&rt.state.sizes, &[0.6, 0.4]);
        rt.key(Key::Tab.into());
        rt.frame(0.05);
        rt.key(Key::Left.into());
        rt.frame(0.05);
        near(&rt.state.sizes, &[0.55, 0.45]);
        rt.key(Key::End.into());
        rt.frame(0.05);
        near(&rt.state.sizes, &[0.8, 0.2]);
    }
}
