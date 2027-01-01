use super::{
    alert::{dim, popping},
    popover::solid,
    *,
};
use rune::{TxHandler, col};

/// A panel over the window for a task of its own. Its content brings the buttons that close
/// it. Escape calls `on_close` too, a press outside does not.
pub fn sheet<S: 'static>(
    key: impl Into<String>,
    open: bool,
    label: &str,
    width: f32,
    content: impl FnOnce() -> El,
    t: &Theme,
    layer: &mut Vec<El>,
    on_close: impl Fn(&mut S, &mut Tx) + 'static,
) {
    if !open {
        return;
    }
    head::Dialog::new(key)
        .open(true)
        .click_outside(false)
        .label(label)
        .content(popping(solid(col().w(width), t, 12.).child(content())))
        .scrim(dim())
        .on_close_handler(TxHandler::new(on_close))
        .build(layer);
}
