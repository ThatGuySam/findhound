use super::*;
pub use rune::Direction;

/// Lays out `e` and everything in it in `dir`. Right to left mirrors rows, alignment, padding,
/// popups and side scrolling. Give arrows that point along the line `mirror_in_rtl`.
pub fn direction(dir: Direction, e: El) -> El {
    e.dir(dir)
}
