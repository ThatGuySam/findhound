use super::{menu::BODY, *};
use rune::{LineCap, Shape, col, el, text};

/// A heading that shows and hides what is below it.
pub fn disclosure<S: 'static>(
    key: impl Into<String>,
    label: &str,
    open: bool,
    content: El,
    t: &Theme,
    on_toggle: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let turn = bezier(0.2, 0.25, 0.1, 0.25, 1.);
    // A shape and not an icon, because the CPU painter shows no steps of an icon's turn.
    let line = vec![[4.5, 2.75], [7.75, 6.], [4.5, 9.25]];
    let arrow = el()
        .size(12., 12.)
        .a11y_hidden()
        .shape(Shape::new().stroke_with(line, false, 1.3, LineCap::Round, t.secondary))
        .rotate(if open { std::f32::consts::FRAC_PI_2 } else { 0. })
        .rotate_motion(turn);
    let head = row().h(24.).gap(6.).pr(4.).center_y().radius(4.).child(arrow);
    let (head, body) = head::Disclosure::new(key, open)
        .trigger(head.child(text(label).font(BODY).color(t.primary)))
        .content(col().w_full().pl(18.).pt(4.).pb(6.).child(content))
        .label(label)
        .on_toggle_tx(on_toggle)
        .build_parts();
    // Always there, so that it can also fold up.
    let body = col().w_full().clip_y().animated_height_auto(open, turn).children(body);
    col().w_full().items_start().child(head).child(body)
}
