use super::*;
use rune::el;

/// A 1 px line across the whole width.
pub fn divider(t: &Theme) -> El {
    el().w_full().h(1.).fill(t.line).role("separator")
}
/// The same between things in a row, as high as the row.
pub fn vertical(t: &Theme) -> El {
    el().w(1.).h_full().fill(t.line).role("separator")
}
