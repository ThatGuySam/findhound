use super::input::{Input, input};
use rune::TextEdit;

/// A text field that wraps and grows with its text. Return starts a new line.
/// It takes the same settings as [`input`].
pub fn textarea(key: impl Into<String>, edit: &TextEdit) -> Input {
    let mut e = input(key, edit);
    e.area = Some((64., None));
    e
}
impl Input {
    /// The least height of a text area, 64 unless set.
    pub fn min_height(mut self, h: f32) -> Self {
        self.area = Some((h, self.area.and_then(|a| a.1)));
        self
    }
    /// A text area scrolls after this many lines.
    pub fn max_lines(mut self, n: usize) -> Self {
        self.area = Some((self.area.map_or(64., |a| a.0), Some(n)));
        self
    }
}
