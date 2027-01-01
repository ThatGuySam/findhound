use super::*;
use rune::LoopSpec;

pub struct Spinner {
    size: f32,
    color: Option<Color>,
}
/// A turning circle for work without a known end. 16 wide unless sized.
pub fn spinner() -> Spinner {
    Spinner { size: 16., color: None }
}
impl Spinner {
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    /// The foreground color unless set.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        // One turn a second. It says that work goes on, so Reduce Motion keeps it.
        icon(&lucide::LOADER_CIRCLE, self.size)
            .color(self.color.unwrap_or(t.foreground))
            .role("status")
            .label("Loading")
            .looping(LoopSpec::rotation(1.).essential(true))
    }
}
