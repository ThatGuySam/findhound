use super::input::shell;
use super::*;
use rune::{HasPopup, Key, PopupItem, PopupMenu, StateAccess, Tx, TxHandler, col, row, text};
use rune_headless as head;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Sm,
    #[default]
    Default,
}
#[derive(Clone)]
struct Choice {
    id: String,
    label: String,
    disabled: bool,
    heading: bool,
}
pub struct NativeSelect {
    key: String,
    value: String,
    choices: Vec<Choice>,
    size: Size,
    label: Option<String>,
    wide: bool,
    disabled: bool,
    invalid: bool,
    on_change: Option<Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>>,
}
/// A select that opens the system's own menu. `value` is the id that is picked.
pub fn native_select(key: impl Into<String>, value: impl Into<String>) -> NativeSelect {
    NativeSelect {
        key: key.into(),
        value: value.into(),
        choices: vec![],
        size: Size::Default,
        label: None,
        wide: false,
        disabled: false,
        invalid: false,
        on_change: None,
    }
}
impl NativeSelect {
    fn add(mut self, id: String, label: String, heading: bool) -> Self {
        self.choices.push(Choice { id, label, disabled: heading, heading });
        self
    }
    pub fn option(self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.add(id.into(), label.into(), false)
    }
    /// Disables the option added last.
    pub fn option_disabled(mut self, on: bool) -> Self {
        if let Some(c) = self.choices.last_mut() {
            c.disabled = on;
        }
        self
    }
    /// A heading for the options that follow.
    pub fn group(self, label: impl Into<String>) -> Self {
        let n = self.choices.len();
        self.add(format!("group{n}"), label.into(), true)
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// What screen readers say.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    /// As wide as its parent, not as its longest option.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    /// Gets the id of the option.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(move |s, id, tx| {
            if let Some(s) = s.cast::<S>() {
                f(s, id, tx);
            }
        }));
        self
    }
    fn menu(&self) -> PopupMenu {
        let mut menu = PopupMenu::new().selected(self.value.clone());
        for (i, c) in self.choices.iter().enumerate() {
            if c.heading && i > 0 {
                menu = menu.separator();
            }
            let item = PopupItem::new(c.id.clone(), c.label.clone()).enabled(!c.disabled);
            menu = menu.item(item.checked(c.id == self.value));
        }
        menu
    }
    pub fn build(self, t: &Theme) -> El {
        let style = text_sm(weight::REGULAR);
        let menu = self.menu();
        let options = || self.choices.iter().filter(|c| !c.heading);
        let now = options().find(|c| c.id == self.value).or_else(|| options().next());
        let now = now.map(|c| c.label.clone()).unwrap_or_default();
        let mut words = col().h(20.).min_w(0.).shrink();
        words = words.child(text(now.clone()).font(style).color(t.foreground).truncate());
        if !self.wide {
            // Unseen copies of all options make it as wide as the longest.
            let ghost = |c: &Choice| text(c.label.clone()).font(style).h(0.).opacity(0.);
            words = words.children(options().map(|c| ghost(c).a11y_hidden()));
        }
        let h = if self.size == Size::Sm { 32. } else { 36. };
        let arrow = glyph(&lucide::CHEVRON_DOWN, 16., t.muted_foreground).opacity(0.5);
        let arrow = arrow.pin(None, Some((h - 16.) / 2. - 1.), Some(13.), None);
        let e = row().h(h).pl(12.).pr(36.).center_y().child(words).child(arrow);
        let e = if self.wide { e.w_full() } else { e.self_start() };
        let mut e = eased(focus_ring(shell(e, t, false, self.invalid), t));
        if t.dark {
            e = e.hover_fill(t.input.alpha(0.075));
        }
        if self.invalid {
            e = invalid_ring(e, t);
        }
        if self.disabled {
            e = e.opacity(0.5);
        }
        let key = self.key;
        let change = self.on_change;
        let open = TxHandler::from_erased({
            let key = key.clone();
            move |_, tx: &mut Tx| {
                let change = change.clone();
                tx.popup_menu_erased(menu.clone(), key.clone(), move |s, id, tx| {
                    if let (Some(f), Some(id)) = (change, id) {
                        f(s, id, tx);
                    }
                });
            }
        });
        let b = head::Button::new(e).has_popup(HasPopup::Menu).disabled(self.disabled);
        let b = if let Some(l) = self.label { b.label(l) } else { b };
        let e = b.on_press(open.clone()).build().a11y_value(now).key(key);
        if self.disabled {
            return e;
        }
        // Arrow keys open it too, as they do on a Mac.
        e.on_key_handler(rune::KeyHandler::from_erased(move |s, ev, tx| {
            let arrow = matches!(ev.key, Key::Up | Key::Down) && ev.mods == rune::Mods::default();
            if arrow {
                open.call(s, tx);
            }
            arrow
        }))
    }
}
