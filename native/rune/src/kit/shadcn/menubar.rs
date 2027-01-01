//! A row of menus, like the one at the top of a desktop window.
use super::menu::{At, Mount, Rows, StateLens, Style, mount, pinned, state_lens, surface_key};
use super::*;
use head::MenuState;
use rune::{Align, BoolHandler, Key, KeyHandler, Tx, TxHandler, row, text};
use rune_headless as head;

/// Which menu of the bar is open, and which submenu in it.
#[derive(Clone, Debug, Default)]
pub struct State {
    open: Option<String>,
    menu: MenuState,
}
impl State {
    pub fn open(&self) -> Option<&str> {
        self.open.as_deref()
    }
    fn show(&mut self, id: Option<String>) {
        self.menu = MenuState::with_open(id.is_some());
        self.open = id;
    }
}
pub struct Menubar {
    key: String,
    name: String,
    menus: Vec<(String, String, Rows)>,
    state: State,
    lens: head::Lens<State>,
}
/// `key` must be unique in the window, `name` is what screen readers say.
pub fn menubar<S: 'static>(
    key: impl Into<String>, name: impl Into<String>, now: &State,
    f: impl for<'a> Fn(&'a mut S) -> &'a mut State + 'static,
) -> Menubar {
    Menubar { key: key.into(), name: name.into(), menus: vec![], state: now.clone(), lens: state_lens(f) }
}
impl Menubar {
    pub fn menu(mut self, id: impl Into<String>, label: impl Into<String>, rows: Rows) -> Self {
        self.menus.push((id.into(), label.into(), rows));
        self
    }
    /// The bar. The open menu goes on `layer`.
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) -> El {
        let Menubar { key, name, menus, state, lens } = self;
        let bar = row().h(36.).w_fit().center_y().gap(4.).px(5.).radius(radius::MD).border(1., t.border);
        let mut bar = head::Listbox::new(&key)
            .as_menubar()
            .label(name)
            .container(shadow_xs(bar.fill(t.background)));
        let ids: Vec<String> = menus.iter().map(|m| m.0.clone()).collect();
        let menu_key = {
            let key = key.clone();
            move |id: &str| format!("{key}-{id}")
        };
        // Opens `id`, with the focus in it. Keys also light its first row.
        let show = {
            let (lens, menu_key) = (lens.clone(), menu_key.clone());
            move |s: rune::StateAccess<'_>, id: &str, tx: &mut Tx| {
                lens(s).show(Some(id.to_owned()));
                tx.focus_when_shown(surface_key(&menu_key(id)), tx.by_keys());
            }
        };
        let mut open_rows = None;
        for (at, (id, label, rows)) in menus.into_iter().enumerate() {
            let open = state.open.as_deref() == Some(id.as_str());
            let words = text(label.clone()).font(text_sm(weight::MEDIUM)).color(t.foreground);
            let mut face = row()
                .center()
                .px(8.)
                .py(4.)
                .radius(radius::SM)
                .hover_group()
                .child(words.a11y_hidden());
            face = if open { face.fill(t.accent) } else { face.focus_fill(t.accent) };
            let (press, hover, keys) = (show.clone(), show.clone(), show.clone());
            let (to_press, to_hover, to_open) = (id.clone(), id.clone(), id.clone());
            let close = lens.clone();
            face = face
                .press_on_down()
                .chain_on_press(TxHandler::from_erased(move |s, tx| match open {
                    true => close(s).show(None),
                    false => press(s, &to_press, tx),
                }))
                .chain_on_key_handler(KeyHandler::from_erased(move |s, ev, tx| {
                    let down = ev.key == Key::Down && ev.mods == rune::Mods::default();
                    if down {
                        keys(s, &to_open, tx);
                    }
                    down
                }));
            // With one menu open, the others open as the pointer arrives. The handler is always
            // there, so that a resting pointer doesn't undo what the arrows did.
            let now = lens.clone();
            face = face.on_hover_change_handler(BoolHandler::from_erased(move |mut s, inside, tx| {
                let other = now(s.reborrow()).open.as_ref().is_some_and(|o| *o != to_hover);
                match inside && other {
                    true => hover(s, &to_hover, tx),
                    false => tx.live_only(),
                }
            }));
            let item = head::MenuItem::new(&id, &label).has_popup(rune::HasPopup::Menu).expanded(open);
            bar = bar.item(item.visual(face));
            if open {
                open_rows = Some((at, label, rows));
            }
        }
        if let Some((at, label, rows)) = open_rows {
            let trigger = format!("{key}-item-{}", ids[at]);
            let close = lens.clone();
            let inner: StateLens = pinned(move |s| &mut lens(s).menu);
            let m = Mount {
                key: menu_key(&ids[at]),
                rows,
                style: Style::Menubar,
                at: At::Key(trigger),
                side: Side::Bottom,
                align: Align::Start,
                gap: 8.,
                shift: -4.,
                min_w: 192.,
                width: None,
                name: Some(label),
                numbers: false,
                state: Some((state.menu.open_submenu_path().to_vec(), inner)),
                close: TxHandler::from_erased(move |s, _| close(s).show(None)),
                return_to: None,
                passive: true,
                sideways: Some(BoolHandler::from_erased(move |s, on, tx| {
                    let to = if on { at + 1 } else { at + ids.len() - 1 } % ids.len();
                    show(s, &ids[to], tx);
                })),
            };
            mount(m, t, layer);
        }
        bar.build()
    }
}

#[cfg(test)]
mod tests {
    use super::super::menu::{self, bench::*};
    use super::*;

    #[derive(Default)]
    struct App {
        bar: State,
        log: Vec<String>,
    }
    fn view(a: &App, _: &mut rune::Cx<App>) -> El {
        let says = |id: &'static str| {
            menu::item(id, id).on_select(move |a: &mut App, _| a.log.push(id.to_owned()))
        };
        let more = menu::sub("more", "more", menu::rows().item(says("deep")));
        let mut layer = vec![];
        let bar = menubar("b", "Main", &a.bar, |a: &mut App| &mut a.bar)
            .menu("file", "File", menu::rows().item(says("new")).item(more))
            .menu("edit", "Edit", menu::rows().item(says("cut")))
            .menu("view", "View", menu::rows().item(says("zoom")))
            .build(&Theme::new(false), &mut layer);
        head::root(rune::col().padding(20.).items_start().size(800., 600.).child(bar), layer)
    }
    #[test]
    fn arrows_and_the_pointer_move_between_open_menus() {
        let mut w = window(App::default(), view);
        press(&mut w, &[Key::Tab, Key::Right]);
        assert_eq!((focused(&w).as_str(), w.state.bar.open()), ("b-item-edit", None));
        press(&mut w, &[Key::Left, Key::Down]);
        assert_eq!((focused(&w).as_str(), w.state.bar.open()), ("b-file-menu-item-new", Some("file")));
        press(&mut w, &[Key::Left]);
        assert_eq!((focused(&w).as_str(), w.state.bar.open()), ("b-view-menu-item-zoom", Some("view")));
        press(&mut w, &[Key::Right, Key::Down, Key::Right, Key::Right]);
        assert_eq!((focused(&w).as_str(), w.state.bar.open()), ("b-edit-menu-item-cut", Some("edit")));
        press(&mut w, &[Key::Escape]);
        assert_eq!((focused(&w).as_str(), w.state.bar.open()), ("b-item-edit", None));
        tap(&mut w, "b-item-file");
        assert_eq!(w.state.bar.open(), Some("file"));
        press(&mut w, &[Key::Right]);
        assert_eq!(w.state.bar.open(), Some("edit"));
        let [x, y] = middle(&w, "b-item-view");
        w.pointer_move(x, y);
        settle(&mut w);
        assert_eq!(w.state.bar.open(), Some("view"));
        tap(&mut w, "b-view-menu-item-zoom");
        assert_eq!((w.state.log.join(" "), w.state.bar.open()), ("zoom".into(), None));
        assert_eq!(focused(&w), "b-item-view");
    }
}
