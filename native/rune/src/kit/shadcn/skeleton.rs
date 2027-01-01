use super::*;
use rune::{Beat, LoopSpec, Sequence, el};

const HALF: Easing = Easing::cubic(0.4, 0., 0.6, 1.);
const PULSE: &[Beat] =
    &[Beat::new(0.), Beat::new(1.).opacity(0.5).easing(HALF), Beat::new(2.).easing(HALF)];

pub struct Skeleton {
    w: Option<f32>,
    h: f32,
    radius: f32,
}
/// A pulsing block where something `h` high will appear. As wide as its parent unless
/// [`Skeleton::w`] says otherwise.
pub fn skeleton(h: f32) -> Skeleton {
    Skeleton { w: None, h, radius: radius::MD }
}
/// A round one, for an avatar.
pub fn skeleton_circle(size: f32) -> Skeleton {
    skeleton(size).w(size).radius(radius::FULL)
}
impl Skeleton {
    pub fn w(mut self, w: f32) -> Self {
        self.w = Some(w);
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let e = el().h(self.h).radius(self.radius).fill(t.accent).a11y_hidden();
        let e = if let Some(w) = self.w { e.w(w) } else { e.w_full() };
        e.looping(LoopSpec::sequence(Sequence::new(PULSE).repeating()))
    }
}
