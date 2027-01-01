use super::*;
use rune::{BoolHandler, Tx, TxHandler};
use rune_headless as head;
use std::{rc::Rc, time::Duration};

/// What one hover card keeps in the app's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HoverState {
    trigger: bool,
    card: bool,
}
impl HoverState {
    pub fn is_open(&self) -> bool {
        self.trigger || self.card
    }
    pub fn close(&mut self) {
        *self = Self::default();
    }
}
pub struct HoverCard {
    key: String,
    open: bool,
    side: Side,
    align: Align,
    gap: f32,
    width: f32,
    delays: (f32, f32),
    trigger: Option<El>,
    children: Vec<El>,
    over_trigger: BoolHandler,
    focus: BoolHandler,
    over_card: BoolHandler,
    escape: TxHandler,
}
/// More about its trigger, shown while the pointer rests on it or on the card. `bind` finds
/// `state` in the app's state. `key` must be unique in the window.
pub fn hover_card<S: 'static>(
    key: impl Into<String>, state: &HoverState, bind: impl Fn(&mut S) -> &mut HoverState + 'static,
) -> HoverCard {
    let bind = Rc::new(bind);
    let set = |f: fn(&mut HoverState, bool)| {
        let bind = bind.clone();
        BoolHandler::new(move |s: &mut S, on, tx: &mut Tx| {
            f(bind(s), on);
            tx.animated();
        })
    };
    HoverCard {
        key: key.into(),
        open: state.is_open(),
        side: Side::Bottom,
        align: Align::Center,
        gap: 4.,
        width: 256.,
        delays: (0.7, 0.3),
        trigger: None,
        children: vec![],
        over_trigger: set(|h, on| h.trigger = on),
        focus: set(|h, on| h.trigger = on),
        over_card: set(|h, on| h.card = on),
        escape: TxHandler::new(move |s: &mut S, _| bind(s).close()),
    }
}
impl HoverCard {
    /// Usually a link.
    pub fn trigger(mut self, e: El) -> Self {
        self.trigger = Some(e);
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
    /// Seconds until it opens and until it closes.
    pub fn delays(mut self, open: f32, close: f32) -> Self {
        self.delays = (open, close);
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
    /// Returns the trigger.
    pub fn build<S>(self, t: &Theme, cx: &Cx<S>, layer: &mut Vec<El>) -> El {
        let (open, close) = self.delays;
        let (open, close) = (Duration::from_secs_f32(open), Duration::from_secs_f32(close));
        let (side, align) =
            placed(cx, &head::hover_card_key(&self.key), self.side, self.align);
        let card = popover::surface(self.width, t).children(self.children);
        let card = popped_at(card, side, align, 0.15).hover_delays(Duration::ZERO, close);
        let mut e = head::HoverCard::new(self.key)
            .open(self.open)
            .content(card)
            .placement(head::Placement::from_parts(self.side, self.align))
            .gap(self.gap)
            .on_trigger_hover_handler(self.over_trigger)
            .on_trigger_focus_handler(self.focus)
            .on_hover_handler(self.over_card)
            .on_escape_handler(self.escape);
        if let Some(trigger) = self.trigger {
            e = e.trigger(trigger);
        }
        e.build(layer).hover_delays(if self.open { Duration::ZERO } else { open }, close)
    }
}

#[cfg(test)]
mod tests {
    use super::super::dialog::tests::*;
    use super::*;
    use rune::text;

    #[test]
    fn waits_and_stays_while_the_pointer_is_on_the_card() {
        let mut rt = rig(|s, t, cx, layer| {
            let e = hover_card("h", &s.hover, |s: &mut Page| &mut s.hover);
            e.trigger(opener(t)).child(text("More")).build(t, cx, layer)
        });
        let (x, y) = middle(&rt, "opener");
        rt.pointer_move(x, y);
        wait(&mut rt, 0.5);
        assert!(!rt.state.hover.is_open());
        wait(&mut rt, 0.3);
        assert!(rt.state.hover.is_open());
        let (x, y) = middle(&rt, "h-card");
        rt.pointer_move(x, y);
        wait(&mut rt, 1.);
        assert!(rt.state.hover.is_open());
        rt.pointer_move(700., 500.);
        wait(&mut rt, 0.2);
        assert!(rt.state.hover.is_open());
        wait(&mut rt, 0.2);
        assert!(!rt.state.hover.is_open());
    }
}
