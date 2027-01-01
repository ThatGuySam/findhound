use super::*;
use rune::{TextHighlight, text};
use std::ops::Range;

/// Text with a soft highlight behind `marks`, the byte ranges that matched. It stays on one line,
/// cut with … when there is no room.
pub fn marked(line: &str, marks: &[Range<usize>], style: TextStyle, ink: Color, t: &Theme) -> El {
    let mark = |m: &Range<usize>| TextHighlight::new(m.clone(), t.mark).radius(3.5).pad(1.5).vpad(0.5);
    let marks: Vec<_> = marks.iter().filter(|m| !m.is_empty()).map(mark).collect();
    text(line.to_string()).font(style).color(ink).truncate().text_highlights(marks)
}
