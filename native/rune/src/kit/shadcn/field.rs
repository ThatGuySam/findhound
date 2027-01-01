use super::*;
use rune::{IntoPressHandler, Link, LinkPaint, LiveRegion, Tx, TxHandler, col, el, row, text};
use rune_headless as head;

/// `text-sm leading-snug`.
const LABEL: f32 = 19.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Orientation {
    /// Label, control and help below each other.
    #[default]
    Vertical,
    /// Label and help on the left, the control on the right.
    Horizontal,
    /// Horizontal from 448 points on. Takes the width of the group around it, which
    /// `cx.layout_size(key)` gives.
    Responsive(f32),
}
pub struct Field {
    key: String,
    label: String,
    weight: f32,
    description: Option<El>,
    details: String,
    errors: Vec<String>,
    orientation: Orientation,
    first: bool,
    after: bool,
    invalid: bool,
    disabled: bool,
    card: Option<bool>,
    press: Option<TxHandler>,
    control: Option<El>,
}
/// A label, a control, and its help or errors. A switch, checkbox or button inside it gets the
/// label as its name. Give a text input its own [`label`](super::input::Input::label).
pub fn field(key: impl Into<String>, label: impl Into<String>) -> Field {
    Field {
        key: key.into(),
        label: label.into(),
        weight: weight::MEDIUM,
        description: None,
        details: String::new(),
        errors: vec![],
        orientation: Orientation::Vertical,
        first: false,
        after: false,
        invalid: false,
        disabled: false,
        card: None,
        press: None,
        control: None,
    }
}
impl Field {
    pub fn control(mut self, e: El) -> Self {
        self.control = Some(e);
        self
    }
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.details = s.into();
        self.description = None;
        self
    }
    /// A description with a link in it, made by [`description`].
    pub fn description_el(mut self, e: El) -> Self {
        self.description = Some(e);
        self
    }
    /// The description below the control, not below the label. Vertical fields only.
    pub fn description_last(mut self, on: bool) -> Self {
        self.after = on;
        self
    }
    /// Shows a message and marks the label. Give the control `invalid` as well.
    pub fn error(mut self, s: Option<impl Into<String>>) -> Self {
        self.errors.extend(s.map(Into::into));
        self
    }
    /// Several messages become a list. Each shows once.
    pub fn errors(mut self, all: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.errors.extend(all.into_iter().map(Into::into));
        self
    }
    /// Marks the label without a message.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    /// Dims the label. Disable the control as well.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn orientation(mut self, o: Orientation) -> Self {
        self.orientation = o;
        self
    }
    pub fn horizontal(self) -> Self {
        self.orientation(Orientation::Horizontal)
    }
    /// The control before the label, as for a checkbox. Horizontal fields only.
    pub fn control_first(mut self) -> Self {
        self.first = true;
        self
    }
    /// The label in regular weight, as in a list of checkboxes.
    pub fn plain(mut self) -> Self {
        self.weight = weight::REGULAR;
        self
    }
    /// A bordered card, tinted while the choice in it is on. Pressing anywhere on it runs
    /// [`Field::on_press`].
    pub fn card(mut self, on: bool) -> Self {
        self.card = Some(on);
        self
    }
    /// Runs when the label is pressed. Use what the switch or checkbox does.
    pub fn on_press<M>(mut self, f: impl IntoPressHandler<M>) -> Self {
        self.press = Some(f.into_tx_handler());
        self
    }
    /// Pressing the label puts the focus on the text input with this key.
    pub fn focuses(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        self.press = Some(TxHandler::any(move |tx: &mut Tx| tx.focus(key.clone(), false)));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let invalid = self.invalid || !self.errors.is_empty();
        let across = match self.orientation {
            Orientation::Vertical => false,
            Orientation::Horizontal => true,
            Orientation::Responsive(w) => w >= 448.,
        };
        let press = if self.disabled { None } else { self.press };
        let ink = if invalid { t.destructive } else { t.foreground };
        // The control carries the name, so the label itself is only for the eye.
        let mut title = text(self.label.clone()).font(font(14., LABEL, self.weight)).color(ink);
        title = title.key("label").wrap().shrink().self_start().a11y_hidden();
        if self.disabled {
            title = title.opacity(0.5);
        }
        if let (Some(f), None) = (&press, self.card) {
            title = title.on_press(f.clone()).preserve_focus_on_press(true);
        }
        let has_details = self.description.is_some() || !self.details.is_empty();
        let details = self.description.or_else(|| {
            has_details.then(|| description(self.details.clone()).build(t))
        });
        let wrong = error_list(&self.errors, t);
        let mut control = self.control;
        if let Some(c) = control.take() {
            let c = if c.label_ref().is_none() { c.label(self.label.clone()) } else { c };
            let c = c.append_control_description(&self.details);
            let c = self.errors.iter().fold(c, |c, e| head::FieldGroup::attach_error(c, e));
            control = Some(c);
        }
        let e = if across {
            let plain = details.is_none() && wrong.is_none();
            let body = col().key("content").grow(1.).shrink().min_w(0.).gap(6.).child(title);
            // `nth-last-2:-mt-1` moves a description up when an error follows it.
            let up = if wrong.is_some() { -4. } else { 0. };
            let body = body.children(details.map(|d| d.mt(up))).children(wrong);
            let e = row().gap(12.);
            let e = if plain { e.center_y() } else { e.items_start() };
            // A 16 high box sits 1 lower, in the middle of the first line.
            let small = self.first && !plain;
            let control = control.map(|c| if small { c.mt(1.) } else { c });
            if self.first { e.children(control).child(body) } else { e.child(body).children(control) }
        } else {
            let e = col().gap(12.).child(title);
            let up = |d: El, second_last: bool| d.mt(if second_last { -4. } else { 0. });
            if self.after {
                let last = wrong.is_some();
                e.children(control).children(details.map(|d| up(d, last))).children(wrong)
            } else {
                let last = wrong.is_none() && control.is_some();
                e.children(details.map(|d| up(d, last))).children(control).children(wrong)
            }
        };
        let e = e.key(self.key).w_full();
        match self.card {
            None => e.role("group"),
            Some(on) => {
                let e = card(e, on, t).role("group");
                match press {
                    Some(f) => e.on_press(f).focusable(false).role("group"),
                    None => e,
                }
            }
        }
    }
}
/// The box of a choice card: `border p-4`, and primary while it is picked.
pub(super) fn card(e: El, on: bool, t: &Theme) -> El {
    let wash = t.primary.alpha(if !on { 0. } else if t.dark { 0.1 } else { 0.05 });
    let e = e.padding(16.).radius(radius::MD).border(1., if on { t.primary } else { t.border });
    e.border_layout().fill(wash).motion(rune::Spring::NONE)
}

pub struct Description {
    text: String,
    links: Vec<(String, String)>,
    press: Option<Box<dyn FnOnce(El) -> El>>,
}
/// Muted text that helps with a field. It wraps.
pub fn description(text: impl Into<String>) -> Description {
    Description { text: text.into(), links: vec![], press: None }
}
impl Description {
    /// Underlines the first place where `words` occur and makes them a link with this id.
    pub fn link(mut self, words: impl Into<String>, id: impl Into<String>) -> Self {
        self.links.push((words.into(), id.into()));
        self
    }
    /// Gets the id of the pressed link.
    pub fn on_link<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.press = Some(Box::new(move |e| e.on_link(f)));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let mut e = text(self.text.clone()).font(font(14., 21., weight::REGULAR));
        e = e.key("description").color(t.muted_foreground).wrap();
        let line = |c| LinkPaint::new().color(c).underline(c).underline_offset(4.);
        let mut spans = vec![];
        for (words, id) in self.links {
            let Some(at) = self.text.find(&words) else { continue };
            let range = at..at + words.len();
            spans.push(rune::TextDecoration::underline(range.clone()).color(t.muted_foreground).offset(4.));
            e = e.link(Link::new(range, id).hover(line(t.primary)));
        }
        if !spans.is_empty() {
            e = e.text_decorations(spans);
        }
        if let Some(f) = self.press {
            e = f(e);
        }
        e
    }
}
/// The errors of a field: one line, or a list when there are several. None without any.
pub fn error_list(errors: &[String], t: &Theme) -> Option<El> {
    let mut all: Vec<&String> = vec![];
    for e in errors.iter().filter(|e| !e.is_empty()) {
        if !all.contains(&e) {
            all.push(e);
        }
    }
    let say = |s: &str| text(s.to_owned()).font(text_sm(weight::REGULAR)).color(t.destructive).wrap();
    let e = match all[..] {
        [] => return None,
        [one] => say(one),
        _ => col().pl(16.).gap(4.).children(all.iter().map(|s| {
            // The browser hangs its bullet in the 16 points on the left.
            let dot = el().absolute(-12., 7.5).size(5., 5.).radius(2.5).fill(t.destructive);
            row().child(dot).child(say(s).shrink())
        })),
    };
    let e = e.key("error").transition(Transition::none());
    Some(e.live_region(LiveRegion::Assertive))
}

pub struct FieldSet {
    legend: Option<(String, bool)>,
    description: Option<El>,
    gap: f32,
    children: Vec<El>,
}
/// A group of fields under a heading.
pub fn field_set() -> FieldSet {
    FieldSet { legend: None, description: None, gap: 24., children: vec![] }
}
impl FieldSet {
    pub fn legend(mut self, s: impl Into<String>) -> Self {
        self.legend = Some((s.into(), false));
        self
    }
    /// A heading as small as a label, for a set of checkboxes or radios.
    pub fn legend_label(mut self, s: impl Into<String>) -> Self {
        self.legend = Some((s.into(), true));
        self
    }
    /// From [`description`].
    pub fn description(mut self, e: El) -> Self {
        self.description = Some(e);
        self
    }
    /// 12 apart in place of 24, for a set that holds a radio group or checkboxes.
    pub fn tight(mut self) -> Self {
        self.gap = 12.;
        self
    }
    pub fn child(mut self, e: El) -> Self {
        self.children.push(e);
        self
    }
    pub fn children(mut self, all: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(all);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        // A legend stands outside the gaps of its set: 12 to the next part, less to a description.
        let small = self.legend.as_ref().is_some_and(|l| l.1);
        let near = match (small, self.children.len()) {
            (false, _) => 6.,
            (true, 1) => 8.,
            _ => 12.,
        };
        let pad = if self.description.is_some() { near } else { 12. };
        let mut root = col().w_full().role("group");
        if let Some((s, small)) = self.legend {
            let style = if small { text_sm(weight::MEDIUM) } else { text_base(weight::MEDIUM) };
            let line = text(s.clone()).font(style).color(t.foreground).wrap();
            root = root.label(s).child(line.mb(pad));
        }
        root.child(col().w_full().gap(self.gap).children(self.description).children(self.children))
    }
}

pub struct FieldGroup {
    gap: f32,
    children: Vec<El>,
}
/// Fields below each other, 28 apart.
pub fn field_group() -> FieldGroup {
    FieldGroup { gap: 28., children: vec![] }
}
impl FieldGroup {
    /// 16 apart, for a group inside another.
    pub fn nested(mut self) -> Self {
        self.gap = 16.;
        self
    }
    /// 12 apart, for checkboxes.
    pub fn checkboxes(mut self) -> Self {
        self.gap = 12.;
        self
    }
    pub fn child(mut self, e: El) -> Self {
        self.children.push(e);
        self
    }
    pub fn children(mut self, all: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(all);
        self
    }
    pub fn build(self) -> El {
        col().w_full().gap(self.gap).children(self.children)
    }
}
/// A line between fields, with a word such as "Or" on it if `label` is not empty. `over` is the
/// color behind it: the background, or card inside a card.
pub fn field_separator(label: &str, over: Color, t: &Theme) -> El {
    let line = el().pin(Some(0.), Some(10.), Some(0.), None).h(1.).fill(t.border);
    let e = row().w_full().h(20.).my(-8.).center().role("separator").child(line);
    if label.is_empty() {
        return e;
    }
    let word = text(label.to_owned()).font(text_sm(weight::REGULAR)).color(t.muted_foreground);
    e.child(row().px(8.).fill(over).child(word))
}
