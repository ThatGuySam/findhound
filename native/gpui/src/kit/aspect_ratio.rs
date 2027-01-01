//! A box that keeps its proportions as its width changes.
use super::*;
use gpui::{prelude::*, px};

/// Width divided by height, such as `16. / 9.`. Fills the width, and children fill the box.
pub fn aspect_ratio(ratio: f32) -> Slot {
    slot(move |el, _| {
        el.relative()
            .w_full()
            .flex_none()
            .aspect_ratio(ratio)
            .overflow_hidden()
    })
}
