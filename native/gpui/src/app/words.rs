//! Text to read: wrapped, with styled parts and links. gpui-base selects and copies it,
//! also across several of these.
use super::*;
use gpui::{
    Bounds, CursorStyle, DispatchPhase, HighlightStyle, HitboxBehavior, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, StyledText, TextLayout, canvas, fill, size,
};
use gpui_base::{TextSelectionHandle, TextSelectionRegistration, TextSelectionRun};
use std::{cell::Cell, ops::Range, rc::Rc};

pub struct Words {
    pub text: SharedString,
    pub styles: Vec<(Range<usize>, HighlightStyle)>,
    /// Parts in another font, such as code.
    pub fonts: Vec<(Range<usize>, SharedString)>,
    pub links: Vec<(Range<usize>, String)>,
    /// Its part in the selection, and its place in reading order.
    pub handle: TextSelectionHandle,
    pub order: u64,
    /// The link that the mouse button went down on.
    pub held: Rc<Cell<Option<usize>>>,
}

impl Words {
    pub fn draw(self, t: &Theme) -> impl IntoElement {
        let words = StyledText::new(self.text.clone())
            .with_highlights(self.styles)
            .with_font_family_overrides(self.fonts);
        let layout = words.layout().clone();
        let color = t.pick(t.color.selection, t.color.primary.opacity(0.2));
        let (text, links, held) = (self.text, Rc::new(self.links), self.held);
        let (handle, order) = (self.handle, self.order);
        let drawn = handle.clone();
        let back = canvas(
            move |bounds, window, cx| {
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                let place = TextSelectionRegistration::new(hitbox.clone(), bounds)
                    .with_text_bounds(vec![bounds])
                    .with_rendered_element(&handle, window, cx)
                    .with_document_order(order);
                handle.register(place, window, cx);
                hitbox
            },
            move |bounds, hitbox, window, cx| {
                let run = TextSelectionRun::new(text, layout.clone(), bounds);
                let chosen = drawn.update_runs(&[run.with_document_order(order)], cx);
                for range in chosen.ranges().iter().flatten() {
                    for area in areas(&layout, range, bounds) {
                        window.paint_quad(fill(area, color))
                    }
                }
                let link = {
                    let (layout, links) = (layout.clone(), links.clone());
                    move |at: At| {
                        let i = layout.index_for_position(at).ok()?;
                        links.iter().position(|(range, _)| range.contains(&i))
                    }
                };
                let over = hitbox.is_hovered(window) && link(window.mouse_position()).is_some();
                let cursor = match over {
                    true => CursorStyle::PointingHand,
                    false => CursorStyle::IBeam,
                };
                window.set_cursor_style(cursor, &hitbox);
                if links.is_empty() {
                    return;
                }
                // Another frame draws the other cursor.
                let (on, box_) = (link.clone(), hitbox.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
                    let now = box_.is_hovered(window) && on(e.position).is_some();
                    if phase == DispatchPhase::Bubble && now != over {
                        window.refresh()
                    }
                });
                let (on, box_, down) = (link.clone(), hitbox.clone(), held.clone());
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, _| {
                    if phase == DispatchPhase::Bubble && box_.is_hovered(window) {
                        let plain = e.button == MouseButton::Left && e.click_count == 1;
                        down.set(on(e.position).filter(|_| plain))
                    }
                });
                // A drag that selects part of a link ends somewhere else, or has chosen text.
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
                        return;
                    }
                    let (from, to) = (held.take(), link(e.position));
                    let selected = gpui_base::TextSelection::has_selection(window, cx);
                    if let (Some(i), true, false) = (to, from == to, selected) {
                        cx.open_url(&links[i].1)
                    }
                })
            },
        );
        div()
            .relative()
            .child(back.absolute().inset_0())
            .child(words)
    }
}

/// The boxes around a selected part: the end of its first line, whole lines, and the
/// start of its last one.
fn areas(layout: &TextLayout, range: &Range<usize>, all: Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    let at = |i| layout.position_for_index(i);
    let (Some(from), Some(to)) = (at(range.start), at(range.end)) else {
        return vec![];
    };
    let high = layout.line_height();
    let area = |left: Pixels, right: Pixels, top: Pixels, bottom: Pixels| {
        Bounds::new(point(left, top), size(right - left, bottom - top))
    };
    if from.y == to.y {
        return vec![area(from.x, to.x, from.y, from.y + high)];
    }
    vec![
        area(from.x, all.right(), from.y, from.y + high),
        area(all.left(), all.right(), from.y + high, to.y),
        area(all.left(), to.x, to.y, to.y + high),
    ]
}
