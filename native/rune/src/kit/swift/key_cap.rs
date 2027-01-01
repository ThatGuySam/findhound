use super::*;
use rune::{row, text};

/// A key as it is printed on the keyboard. One cap per key.
pub fn key_cap(key: &str, t: &Theme) -> El {
    let many = key.chars().count() > 1;
    let face = text(key.to_string()).font(font(11., 14., 500.)).color(t.secondary);
    // A word gets 3 more at each side of the smallest cap.
    let e = row().center().h(20.).min_w(if many { 26. } else { 20. }).px(if many { 3. } else { 0. });
    soft(e, radius::KEY).fill(t.control).child(face).a11y_hidden()
}
