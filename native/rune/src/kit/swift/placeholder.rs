use super::*;
use rune::{LoopSpec, col, el, row};

/// A row that stands in for a result while a search waits, 50 high. `i` is its place, which sets
/// how long its title is. It fades to 45% and back, and holds still with Reduce Motion.
pub fn placeholder(i: usize, t: &Theme) -> El {
    let bar = |w: f32, h: f32| el().size(w, h).radius(h / 2.).fill(t.control);
    let lines = col().gap(7.).child(bar(190. + (i * 67 % 130) as f32, 9.)).child(bar(120., 7.));
    let square = soft(el().size(28., 28.), radius::TILE).fill(t.control);
    row()
        .w_full()
        .h(50.)
        .px(10.)
        .gap(12.)
        .center_y()
        .child(square)
        .child(lines)
        // The first value is the one at rest.
        .looping(LoopSpec::opacity(1.4, 0., 1., 0.45))
        .a11y_hidden()
}
