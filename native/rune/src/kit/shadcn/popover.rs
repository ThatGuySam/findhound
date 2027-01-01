use super::*;
use rune::{Tx, TxHandler, col, text};
use rune_headless as head;

/// The box that popovers and hover cards share.
pub(super) fn surface(w: f32, t: &Theme) -> El {
    let e = col().w(w).padding(16.).radius(radius::MD).fill(t.popover).border(1., t.border).border_layout();
    shadow_md(e).color(t.popover_foreground)
}
/// A title with a description under it, for the top of a popover.
pub fn header(title: impl Into<String>, description: impl Into<String>, t: &Theme) -> El {
    let (title, description) = (title.into(), description.into());
    let line = |s: String, w: f32, c| text(s).font(text_sm(w)).color(c).wrap();
    let mut e = col().gap(4.);
    if !title.is_empty() {
        e = e.child(line(title, weight::MEDIUM, t.popover_foreground));
    }
    if !description.is_empty() {
        e = e.child(line(description, weight::REGULAR, t.muted_foreground));
    }
    e
}
pub struct Popover {
    key: String,
    open: bool,
    name: String,
    side: Side,
    align: Align,
    gap: f32,
    width: f32,
    modal: bool,
    trigger: Option<El>,
    children: Vec<El>,
    close: Option<TxHandler>,
}
/// A box with anything in it, beside its trigger. `key` must be unique in the window.
pub fn popover(key: impl Into<String>, open: bool) -> Popover {
    Popover {
        key: key.into(),
        open,
        name: String::new(),
        side: Side::Bottom,
        align: Align::Center,
        gap: 4.,
        width: 288.,
        modal: false,
        trigger: None,
        children: vec![],
        close: None,
    }
}
impl Popover {
    /// What opens it, usually a button that flips `open`.
    pub fn trigger(mut self, e: El) -> Self {
        self.trigger = Some(e);
        self
    }
    /// What screen readers call it.
    pub fn name(mut self, s: impl Into<String>) -> Self {
        self.name = s.into();
        self
    }
    /// The side it prefers. It takes the other one when there is no room.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    /// Distance from the trigger.
    pub fn gap(mut self, g: f32) -> Self {
        self.gap = g;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// Keeps Tab inside while open.
    pub fn modal(mut self, on: bool) -> Self {
        self.modal = on;
        self
    }
    pub fn child(mut self, e: El) -> Self {
        self.children.push(e);
        self
    }
    pub fn children(mut self, e: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(e);
        self
    }
    /// Runs on Escape and on a press outside. Set `open` to false in it.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(TxHandler::new(f));
        self
    }
    /// Returns the trigger.
    pub fn build<S>(self, t: &Theme, cx: &Cx<S>, layer: &mut Vec<El>) -> El {
        let (side, align) = placed(cx, &head::content_key(&self.key), self.side, self.align);
        let show = surface(self.width, t).children(self.children);
        let mut e = head::Popover::new(self.key)
            .open(self.open)
            .content(popped_at(show, side, align, 0.15))
            .placement(head::Placement::from_parts(self.side, self.align))
            .gap(self.gap)
            .modal(self.modal)
            .label(self.name);
        if let Some(trigger) = self.trigger {
            e = e.trigger(trigger);
        }
        if let Some(f) = self.close {
            e = e.on_close_handler(f);
        }
        e.build(layer)
    }
}

#[cfg(test)]
mod tests {
    use super::super::dialog::tests::*;
    use super::*;
    use rune::Key;

    #[test]
    fn closes_from_outside_and_from_its_trigger() {
        let mut rt = rig(|s, t, cx, layer| {
            let e = popover("p", s.open).trigger(opener(t)).child(text("Hello"));
            e.on_close(|s: &mut Page, _| s.open = false).build(t, cx, layer)
        });
        for way in 0..3 {
            click(&mut rt, "opener");
            wait(&mut rt, 0.3);
            assert!(rect(&rt, "p-content").is_some(), "{way}");
            match way {
                0 => press(&mut rt, Key::Escape),
                1 => click_at(&mut rt, (700., 500.)),
                _ => click(&mut rt, "opener"),
            }
            wait(&mut rt, 0.3);
            assert!(!rt.state.open && rect(&rt, "p-content").is_none(), "{way}");
        }
    }
    #[test]
    fn says_which_side_it_took() {
        let mut rt = rig(|s, t, cx, layer| {
            let (side, _) = placed(cx, "p-content", Side::Top, Align::Center);
            let tall = col().h(200.).child(text(format!("{side:?}")).key("side"));
            let e = popover("p", s.open).trigger(opener(t)).side(Side::Top).child(tall);
            e.build(t, cx, layer)
        });
        click(&mut rt, "opener");
        wait(&mut rt, 0.3);
        let (button, card) = (rect(&rt, "opener").unwrap(), rect(&rt, "p-content").unwrap());
        assert_eq!(card[1], button[1] + button[3] + 4.);
        let side = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("side"));
        assert!(format!("{side:?}").contains("Bottom"));
    }
}
