//! A menu that a button opens, or that the app opens beside any element.
use super::menu::{At, Mount, Rows, StateLens, Style, mount, rows, state_lens};
use super::*;
use head::MenuState;
use rune::{Align, BoolHandler, Key, KeyHandler, Tx, TxHandler, el};
use rune_headless as head;

pub struct DropdownMenu {
    key: String,
    trigger: Option<El>,
    anchor: Option<String>,
    rows: Rows,
    open: bool,
    state: Option<(Vec<String>, StateLens)>,
    changed: Option<BoolHandler>,
    side: Side,
    align: Align,
    gap: f32,
    width: Option<f32>,
    min_w: f32,
    name: Option<String>,
    numbers: bool,
    return_to: Option<String>,
}
/// `key` must be unique in the window.
pub fn dropdown_menu(key: impl Into<String>) -> DropdownMenu {
    DropdownMenu {
        key: key.into(),
        trigger: None,
        anchor: None,
        rows: rows(),
        open: false,
        state: None,
        changed: None,
        side: Side::Bottom,
        align: Align::Start,
        gap: 4.,
        width: None,
        min_w: 128.,
        name: None,
        numbers: false,
        return_to: None,
    }
}
impl DropdownMenu {
    /// The button that opens it. It gets the key `{key}-trigger`.
    pub fn trigger(mut self, e: El) -> Self {
        self.trigger = Some(e);
        self
    }
    /// Opens beside the element with this key instead of a trigger. That element gets the
    /// focus back too, unless focus was somewhere else before.
    pub fn anchor(mut self, key: impl Into<String>) -> Self {
        self.anchor = Some(key.into());
        self
    }
    pub fn rows(mut self, r: Rows) -> Self {
        self.rows = r;
        self
    }
    /// For a menu without submenus. Pair it with `on_open_change`.
    pub fn open(mut self, on: bool) -> Self {
        self.open = on;
        self
    }
    /// Keeps the menu and its submenus open or closed in the app's state.
    pub fn state<S: 'static>(
        mut self, now: &MenuState, f: impl for<'a> Fn(&'a mut S) -> &'a mut MenuState + 'static,
    ) -> Self {
        self.open = now.is_open();
        self.state = Some((now.open_submenu_path().to_vec(), state_lens(f)));
        self
    }
    /// The trigger, a chosen row, Escape or a press outside asks to open or close.
    pub fn on_open_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.changed = Some(BoolHandler::from_erased(move |s, on, tx| f(s.downcast::<S>(), on, tx)));
        self
    }
    /// Below the trigger unless this says otherwise. It flips when there is no room.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    pub fn gap(mut self, points: f32) -> Self {
        self.gap = points;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_w = w;
        self
    }
    /// What screen readers call the menu.
    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// 1 to 9 pick a row at once, and each row shows its number.
    pub fn number_keys(mut self) -> Self {
        self.numbers = true;
        self
    }
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.return_to = Some(key.into());
        self
    }
    /// The trigger. The open menu goes on `layer`.
    pub fn build(mut self, t: &Theme, layer: &mut Vec<El>) -> El {
        let set = setter(self.state.as_ref().map(|s| s.1.clone()), self.changed.take());
        let trigger_key = head::trigger_key(&self.key);
        let trigger = self.trigger.take().map(|e| {
            let (press, keys, open) = (set.clone(), set.clone(), self.open);
            e.key(trigger_key.clone())
                .expanded(open)
                .has_popup(rune::HasPopup::Menu)
                .press_on_return()
                .press_on_down()
                .chain_on_press(TxHandler::from_erased(move |s, tx| press.call(s, !open, tx)))
                .chain_on_key_handler(KeyHandler::from_erased(move |s, ev, tx| {
                    let down = ev.key == Key::Down && ev.mods == rune::Mods::default();
                    if down && !open {
                        keys.call(s, true, tx);
                    }
                    down
                }))
        });
        if self.open {
            let m = Mount {
                key: self.key,
                rows: self.rows,
                style: Style::Dropdown,
                at: At::Key(self.anchor.unwrap_or(trigger_key)),
                side: self.side,
                align: self.align,
                gap: self.gap,
                shift: 0.,
                min_w: self.min_w,
                width: self.width,
                name: self.name,
                numbers: self.numbers,
                state: self.state,
                close: TxHandler::from_erased(move |s, tx| set.call(s, false, tx)),
                return_to: self.return_to,
                passive: false,
                sideways: None,
            };
            mount(m, t, layer);
        }
        trigger.unwrap_or_else(el)
    }
}
/// Opens or closes `lens`, then tells the app.
pub(super) fn setter(lens: Option<StateLens>, changed: Option<BoolHandler>) -> BoolHandler {
    BoolHandler::from_erased(move |mut s, on, tx| {
        if let Some(lens) = &lens {
            let state = lens(s.reborrow());
            if on { state.open() } else { state.close() }
        }
        if let Some(f) = &changed {
            f.call(s, on, tx);
        }
    })
}
