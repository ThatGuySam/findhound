use super::{divider::divider, *};
use rune::col;

/// The top row of the window, 52 high with a line below. It starts 90 from the left, after the
/// window's own buttons.
pub fn header(content: impl IntoIterator<Item = El>, t: &Theme) -> El {
    let e = row().w_full().h(52.).pl(90.).pr(12.).gap(10.).center_y().children(content);
    col().w_full().child(e).child(divider(t))
}
/// The bottom row, 40 high with a line above. Put `row().grow(1.)` between its left and right.
pub fn footer(content: impl IntoIterator<Item = El>, t: &Theme) -> El {
    let e = row().w_full().h(40.).pl(18.).pr(10.).gap(14.).center_y().children(content);
    col().w_full().child(divider(t)).child(e)
}
