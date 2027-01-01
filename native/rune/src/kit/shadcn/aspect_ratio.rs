use super::*;
use rune::el;

pub struct AspectRatio {
    ratio: f32,
    child: Option<El>,
    radius: f32,
}
/// As wide as its parent, and `ratio` times as wide as high: `aspect_ratio(16. / 9.)`.
pub fn aspect_ratio(ratio: f32) -> AspectRatio {
    AspectRatio { ratio, child: None, radius: 0. }
}
impl AspectRatio {
    /// Fills the box.
    pub fn child(mut self, e: El) -> Self {
        self.child = Some(e);
        self
    }
    /// Cuts the content off at round corners.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    pub fn build(self) -> El {
        let mut e = el().w_full().aspect_ratio(self.ratio);
        if self.radius > 0. {
            e = e.radius(self.radius).clip_rounded(self.radius);
        }
        e.children(self.child.map(|c| c.pin(Some(0.), Some(0.), Some(0.), Some(0.))))
    }
}
