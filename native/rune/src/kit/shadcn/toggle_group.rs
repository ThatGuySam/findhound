use super::*;
use super::button_group::joined;
use super::toggle::{Face, Size, Variant};
use rune::{Orientation, Tx, col, row};
use rune_headless as head;

/// Adds the handler, knowing what each item turns to when pressed.
type Attach = Box<dyn FnOnce(head::Segmented, Vec<bool>) -> head::Segmented>;

pub struct Item {
    id: String,
    label: String,
    name: Option<String>,
    icon: Option<&'static Icon>,
    content: Option<El>,
    disabled: bool,
}
/// One choice. `id` is what the group reports.
pub fn item(id: impl Into<String>, label: impl Into<String>) -> Item {
    let (id, label) = (id.into(), label.into());
    Item { id, label, name: None, icon: None, content: None, disabled: false }
}
/// A choice with only an icon. `name` is what screen readers say.
pub fn icon_item(id: impl Into<String>, icon: &'static Icon, name: impl Into<String>) -> Item {
    item(id, "").icon(icon).name(name)
}
impl Item {
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Anything after the icon and label. It keeps its own colors.
    pub fn child(mut self, e: El) -> Self {
        self.content = Some(e);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}
pub struct ToggleGroup {
    key: String,
    name: String,
    items: Vec<Item>,
    on: Vec<String>,
    multiple: bool,
    required: bool,
    variant: Variant,
    size: Size,
    spacing: f32,
    height: Option<f32>,
    vertical: bool,
    disabled: bool,
    invalid: bool,
    change: Option<Attach>,
}
/// Toggles that belong together. One can be on, or several with [`ToggleGroup::multiple`].
/// `name` is what screen readers say.
pub fn toggle_group(
    key: impl Into<String>, name: impl Into<String>, items: impl IntoIterator<Item = Item>,
) -> ToggleGroup {
    ToggleGroup {
        key: key.into(),
        name: name.into(),
        items: items.into_iter().collect(),
        on: vec![],
        multiple: false,
        required: false,
        variant: Variant::Default,
        size: Size::Default,
        spacing: 0.,
        height: None,
        vertical: false,
        disabled: false,
        invalid: false,
        change: None,
    }
}
impl ToggleGroup {
    /// The item that is on, if any.
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.on = id.map(String::from).into_iter().collect();
        self
    }
    /// Lets several items be on: these.
    pub fn multiple<I: Into<String>>(mut self, on: impl IntoIterator<Item = I>) -> Self {
        self.multiple = true;
        self.on = on.into_iter().map(Into::into).collect();
        self
    }
    /// Pressing the only item that is on does nothing, so there is always a choice.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// Points between items. At 0 they touch and share their borders.
    pub fn spacing(mut self, gap: f32) -> Self {
        self.spacing = gap;
        self
    }
    /// Height of every item, for content that is taller than text.
    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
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
    /// Gets the pressed item's id and whether it is on now. Without `multiple`, the others
    /// are off then.
    pub fn on_change<S: 'static>(
        mut self, f: impl Fn(&mut S, &str, bool, &mut Tx) + 'static,
    ) -> Self {
        let required = self.required;
        self.change = Some(Box::new(move |g, next| {
            let last = next.iter().filter(|on| !**on).count() == 1;
            g.on_select_tx(move |s: &mut S, i, id, tx| {
                if next[i] || !required || !last {
                    f(s, id, next[i], tx)
                }
            })
        }));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let count = self.items.len();
        let is_on = |i: &Item| self.on.contains(&i.id);
        let next: Vec<bool> = self.items.iter().map(|i| !is_on(i)).collect();
        let base = if self.vertical { col().items_stretch() } else { row().center_y() };
        let mut group = head::Segmented::new(self.key)
            .label(self.name)
            .orientation(if self.vertical { Orientation::Vertical } else { Orientation::Horizontal })
            .container(base.gap(self.spacing).radius(radius::MD))
            .disabled(self.disabled)
            // Arrows only move focus. Space, Return or a click choose.
            .no_focus_follows();
        if self.multiple {
            group = group.as_toggle();
        }
        for (i, item) in self.items.into_iter().enumerate() {
            let on = self.on.contains(&item.id);
            let name = item.name.unwrap_or_else(|| item.label.clone());
            let off = item.disabled || self.disabled;
            let face = Face {
                label: item.label,
                icon: item.icon,
                icon_on: None,
                content: item.content,
                on,
                variant: self.variant,
                size: self.size,
                invalid: self.invalid,
                grouped: true,
                touching: self.spacing <= 0.,
            };
            let mut e = face.draw(t);
            if self.spacing <= 0. {
                e = joined(e, i == 0, i + 1 == count, self.vertical);
            }
            if let Some(h) = self.height {
                e = e.h(h);
            }
            if off {
                e = e.layer_opacity(0.5);
            }
            group = group.item(head::SegmentedItem::new(item.id, name).selected(on).disabled(off).visual(e));
        }
        if let Some(attach) = self.change {
            group = attach(group, next);
        }
        group.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    #[derive(Default)]
    struct State {
        on: Vec<String>,
        multiple: bool,
        required: bool,
    }
    fn view(s: &State, _: &mut Cx<State>) -> El {
        let items = [item("a", "A"), item("b", "B").disabled(true), item("c", "C")];
        let g = toggle_group("g", "Group", items);
        let mut g = if s.multiple {
            g.multiple(s.on.clone())
        } else {
            g.selected(s.on.first().map(String::as_str))
        };
        if s.required {
            g = g.required();
        }
        let g = g.on_change(|s: &mut State, id, on, _| {
            if !s.multiple {
                s.on.clear();
            }
            s.on.retain(|x| x != id);
            if on {
                s.on.push(id.into());
            }
        });
        col().child(g.build(&Theme::new(false)))
    }
    fn start(multiple: bool, required: bool) -> Runtime<State> {
        let state = State { on: vec!["a".into()], multiple, required };
        let mut rt = Runtime::new(state, view, (300., 100.), Env::new(true, 1.));
        rt.frame(0.05);
        rt
    }
    fn key(rt: &mut Runtime<State>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(0.05);
    }
    #[test]
    fn one_item_turns_on_and_off_unless_required() {
        let mut rt = start(false, false);
        rt.click("g-item-2");
        assert_eq!(rt.state.on, ["c"]);
        rt.frame(0.05);
        rt.click("g-item-2");
        assert!(rt.state.on.is_empty());
        let mut rt = start(false, true);
        rt.click("g-item-0");
        assert_eq!(rt.state.on, ["a"]);
    }
    #[test]
    fn arrows_skip_disabled_items_and_only_space_chooses() {
        for multiple in [false, true] {
            let mut rt = start(multiple, false);
            key(&mut rt, Key::Tab);
            key(&mut rt, Key::Right);
            assert_eq!(rt.state.on, ["a"]);
            let all = rt.elements();
            assert!(all.iter().any(|e| e.key.as_deref() == Some("g-item-2") && e.focus_visible));
            key(&mut rt, Key::Text(" ".into()));
            let want: &[&str] = if multiple { &["a", "c"] } else { &["c"] };
            assert_eq!(rt.state.on, want);
        }
    }
}
