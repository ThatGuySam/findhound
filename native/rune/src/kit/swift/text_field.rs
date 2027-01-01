use super::*;
use button::{BODY, Size, prompt};
use rune::{Key, KeyEvent, TextEdit, Tx, row, text_input};
use rune_headless as head;
use std::rc::Rc;

/// The box of a text field. It shows its ring for a click too, as macOS does for text.
pub fn frame(e: El, size: Size, t: &Theme) -> El {
    let (face, edge) = if t.dark {
        (Color::WHITE.alpha(0.07), Color::WHITE.alpha(0.13))
    } else {
        (Color::WHITE, Color::BLACK.alpha(0.12))
    };
    let under = Shadow { inset: true, ..shade(-0.5, 0., 0., if t.dark { 0. } else { 0.16 }) };
    soft(e, size.radius())
        .fill(face)
        .border(0.5, edge)
        .box_shadow(under)
        .focus_within_ring(3., 0., t.accent.alpha(0.5))
}
/// A filled circle with a cross, to clear a field.
pub static CLEAR: Icon = Icon {
    name: "swift-clear",
    view: 16.,
    body: r#"<path fill="currentColor" fill-rule="evenodd" d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1ZM5.9 5.05a.6.6 0 0 0-.85.85L7.15 8l-2.1 2.1a.6.6 0 0 0 .85.85L8 8.85l2.1 2.1a.6.6 0 0 0 .85-.85L8.85 8l2.1-2.1a.6.6 0 0 0-.85-.85L8 7.15Z"/>"#,
};
static GLASS: Icon = Icon {
    name: "swift-search",
    view: 16.,
    body: r#"<g stroke="currentColor" stroke-width="1.4" stroke-linecap="round" fill="none"><circle cx="6.8" cy="6.8" r="4.6"/><path d="M10.3 10.3 14 14"/></g>"#,
};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Search,
    Secure,
}
type Wire = Box<dyn FnOnce(head::text_field::TextField) -> head::text_field::TextField>;
type Clear = Rc<dyn Fn(rune::StateAccess<'_>, &mut Tx)>;

pub struct TextField<'a> {
    key: String,
    label: String,
    edit: &'a TextEdit,
    kind: Kind,
    size: Size,
    placeholder: String,
    width: Option<f32>,
    disabled: bool,
    wires: Vec<Wire>,
    clear: Option<Clear>,
}
fn new(key: String, label: String, edit: &TextEdit, kind: Kind) -> TextField<'_> {
    TextField {
        key,
        label,
        edit,
        kind,
        size: Size::Regular,
        placeholder: String::new(),
        width: None,
        disabled: false,
        wires: vec![],
        clear: None,
    }
}
/// One line of text. `key` must be unique in the window, and `on_edit` says where `edit` lives.
pub fn text_field(key: impl Into<String>, label: impl Into<String>, edit: &TextEdit) -> TextField<'_> {
    new(key.into(), label.into(), edit, Kind::Plain)
}
/// With a magnifier, and a button to clear it once there is text. Escape clears it too.
pub fn search_field(key: impl Into<String>, label: impl Into<String>, edit: &TextEdit) -> TextField<'_> {
    new(key.into(), label.into(), edit, Kind::Search).placeholder("Search")
}
/// Shows bullets instead of the text, which can't be copied.
pub fn secure_field(key: impl Into<String>, label: impl Into<String>, edit: &TextEdit) -> TextField<'_> {
    new(key.into(), label.into(), edit, Kind::Secure)
}
impl TextField<'_> {
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }
    /// Without this it takes the width of its parent.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        let f = Rc::new(f);
        let (edit, key) = (f.clone(), self.key.clone());
        self.wires.push(Box::new(move |b| b.on_edit::<S>(move |s| edit(s))));
        self.clear = Some(Rc::new(move |s, tx| {
            let edit = f(s.downcast::<S>());
            *edit = TextEdit::new("");
            edit.focused = true;
            tx.focus(key.clone(), false);
        }));
        self
    }
    /// After every change, also when the text is cleared. Set `on_edit` first.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let typed = f.clone();
        self.wires.push(Box::new(move |b| b.on_change::<S>(move |s, tx| typed(s, tx))));
        if let Some(clear) = self.clear.take() {
            self.clear = Some(Rc::new(move |mut s, tx| {
                clear(s.reborrow(), tx);
                f(s.downcast::<S>(), tx);
            }));
        }
        self
    }
    /// Return.
    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.wires.push(Box::new(move |b| b.on_submit::<S>(f)));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let style = if self.size == Size::Large { BODY } else { self.size.font() };
        let input = text_input(self.edit, style)
            .grow(1.)
            .select_all_on_focus(true)
            .min_w(0.)
            .color(t.primary)
            .caret(t.accent, t.accent.alpha(0.35));
        let mut b = head::text_field::TextField::wrap(input)
            .single_line()
            .key(self.key.clone())
            .label(self.label)
            .placeholder(self.placeholder, t.tertiary)
            .secure(self.kind == Kind::Secure)
            .disabled(self.disabled);
        for wire in self.wires {
            b = wire(b);
        }
        let search = self.kind == Kind::Search;
        let clear = self.clear.filter(|_| search && !self.disabled && !self.edit.text.is_empty());
        if let Some(clear) = clear.clone() {
            b = b.on_key_handler(rune::KeyHandler::from_erased(move |s, e: &KeyEvent, tx| {
                let hit = e.key == Key::Escape;
                if hit {
                    clear(s, tx);
                }
                hit
            }));
        }
        let mut e = row().h(self.size.height()).px(if search { 5. } else { 7. }).gap(4.).center_y();
        e = match self.width {
            Some(w) => e.w(w),
            None => e.w_full(),
        };
        if search {
            e = e.child(glyph(&GLASS, 14., t.secondary));
        }
        e = frame(e.child(b.build()), self.size, t);
        if let Some(clear) = clear {
            let face = row().size(16., 16.).center().child(glyph(&CLEAR, 14., t.secondary)).press_color(t.primary);
            let press = rune::TxHandler::from_erased(move |s, tx| clear(s, tx));
            let button = head::Button::new(prompt(face)).label("Clear").focusable(false).on_press(press);
            e = e.child(button.build().key(format!("{}-clear", self.key)));
        }
        if self.disabled { e.layer_opacity(0.45) } else { e }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Mods, Runtime, col};

    struct App {
        search: TextEdit,
        changes: usize,
    }
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let field = search_field("search", "Search", &s.search)
            .width(150.)
            .on_edit(|s: &mut App| &mut s.search)
            .on_change(|s: &mut App, _| s.changes += 1);
        col().padding(20.).items_start().child(field.build(&Theme::new(false, rgb(0x0a84ff))))
    }
    fn start() -> Runtime<App> {
        let app = App { search: TextEdit::new("budget"), changes: 0 };
        let mut rt = Runtime::new(app, view, (300., 100.), Env::new(false, 1.));
        rt.frame(0.);
        rt
    }
    fn click(rt: &mut Runtime<App>, key: &str) {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1. / 60.);
    }
    #[test]
    fn clear_button_empties_and_keeps_typing() {
        let mut rt = start();
        click(&mut rt, "search-clear");
        assert_eq!((rt.state.search.text.as_str(), rt.state.changes), ("", 1));
        assert!(rt.find("search-clear").is_none());
        rt.key(KeyEvent { key: Key::Text("a".into()), mods: Mods::default() });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.search.text, "a");
    }
    #[test]
    fn escape_empties() {
        let mut rt = start();
        click(&mut rt, "search");
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(1. / 60.);
        assert_eq!((rt.state.search.text.as_str(), rt.state.changes), ("", 1));
    }
}
