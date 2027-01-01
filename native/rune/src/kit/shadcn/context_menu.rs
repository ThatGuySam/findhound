//! A menu at the pointer, for a right click.
use super::menu::{At, Mount, Rows, StateLens, Style, mount, rows, state_lens};
use super::dropdown_menu::setter;
use super::*;
use head::MenuState;
use rune::{Align, BoolHandler, Tx, TxHandler};
use rune_headless as head;

pub struct ContextMenu {
    key: String,
    at: Option<(f32, f32)>,
    rows: Rows,
    state: Option<(Vec<String>, StateLens)>,
    closed: Option<BoolHandler>,
    width: Option<f32>,
    name: Option<String>,
    return_to: Option<String>,
}
/// Open at `at`, a point in the window, and closed without one. Take the point from
/// `El::on_secondary_press`.
pub fn context_menu(key: impl Into<String>, at: Option<(f32, f32)>) -> ContextMenu {
    ContextMenu {
        key: key.into(),
        at,
        rows: rows(),
        state: None,
        closed: None,
        width: None,
        name: None,
        return_to: None,
    }
}
impl ContextMenu {
    pub fn rows(mut self, r: Rows) -> Self {
        self.rows = r;
        self
    }
    /// Only submenus need this. The menu itself is open while it has a point.
    pub fn state<S: 'static>(
        mut self, now: &MenuState, f: impl for<'a> Fn(&'a mut S) -> &'a mut MenuState + 'static,
    ) -> Self {
        self.state = Some((now.open_submenu_path().to_vec(), state_lens(f)));
        self
    }
    /// A chosen row, Escape or a press outside. Clear the point here.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.closed = Some(BoolHandler::from_erased(move |s, _, tx| f(s.downcast::<S>(), tx)));
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    /// What screen readers call the menu.
    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Where focus goes afterwards when nothing had it before.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.return_to = Some(key.into());
        self
    }
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) {
        let Some((x, y)) = self.at else { return };
        let set = setter(self.state.as_ref().map(|s| s.1.clone()), self.closed);
        let m = Mount {
            key: self.key,
            rows: self.rows,
            style: Style::Context,
            at: At::Point(x, y),
            side: Side::Right,
            align: Align::Start,
            gap: 2.,
            shift: 0.,
            min_w: 128.,
            width: self.width,
            name: self.name,
            numbers: false,
            state: self.state,
            close: TxHandler::from_erased(move |s, tx| set.call(s, false, tx)),
            return_to: self.return_to,
            passive: false,
            sideways: None,
        };
        mount(m, t, layer);
    }
}
