use super::*;
use rune::{KeyEvent, Span, Spring, TextEdit, Tx, row, text, text_input};
use rune_headless as head;
use std::ops::Range;

/// 150 ms for the colors that change with the state, such as a border on focus.
pub(super) const SETTLE: Spring = Spring::from_motion(0.15, 0.);

/// The box of every text control: border, shadow, and the ring while it has focus. A field on
/// the web shows its ring after a click too, because it takes typing.
pub(super) fn shell(e: El, t: &Theme, focused: bool, invalid: bool) -> El {
    let (edge, ring) = match (invalid, focused) {
        (true, _) => (t.destructive, t.destructive.alpha(if t.dark { 0.4 } else { 0.2 })),
        (_, true) => (t.ring, t.ring.alpha(0.5)),
        _ => (t.input, t.ring.alpha(0.5)),
    };
    let e = e.radius(radius::MD).border(1., edge).border_layout().fill(well(t));
    shadow_xs(e.outline(3., 0., if focused { ring } else { ring.alpha(0.) }).motion(SETTLE))
}
/// `bg-transparent dark:bg-input/30`.
pub(super) fn well(t: &Theme) -> Color {
    if t.dark { t.input.alpha(0.045) } else { t.input.alpha(0.) }
}

/// Made by [`input`] and by [`textarea`](super::textarea::textarea).
pub struct Input {
    pub(super) key: String,
    pub(super) focused: bool,
    pub(super) invalid: bool,
    pub(super) disabled: bool,
    /// The least height with the padding, then the most lines before it scrolls.
    pub(super) area: Option<(f32, Option<usize>)>,
    raw: El,
    picked: Range<usize>,
    secure: bool,
    read_only: bool,
    required: bool,
    label: Option<String>,
    description: Option<String>,
    placeholder: String,
    edits: head::EditActs,
}
/// A one-line text field, as wide as its parent. `key` also takes focus: `tx.focus(key, false)`.
/// Bind it with [`Input::on_edit`].
pub fn input(key: impl Into<String>, edit: &TextEdit) -> Input {
    let (a, b) = edit.range();
    Input {
        key: key.into(),
        focused: edit.focused,
        invalid: false,
        disabled: false,
        area: None,
        raw: text_input(edit, text_sm(weight::REGULAR)),
        picked: if edit.is_secure() { 0..0 } else { a..b },
        secure: false,
        read_only: false,
        required: false,
        label: None,
        description: None,
        placeholder: String::new(),
        edits: head::EditActs::new(),
    }
}
impl Input {
    pub fn placeholder(mut self, s: impl Into<String>) -> Self {
        self.placeholder = s.into();
        self
    }
    /// What screen readers say. Without it they read the placeholder.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    /// Help that screen readers add to the label.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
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
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }
    pub fn required(mut self, on: bool) -> Self {
        self.required = on;
        self
    }
    /// Dots in place of the text, for a password.
    pub fn secure(mut self, on: bool) -> Self {
        self.secure = on;
        self
    }
    pub fn max_len(mut self, n: usize) -> Self {
        self.raw = self.raw.max_len(n);
        self
    }
    /// Where the text lives in the app's state.
    pub fn on_edit<S: 'static>(
        mut self,
        f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    ) -> Self {
        self.edits.edit(f);
        self
    }
    /// After each change of the text.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.edits.change(f);
        self
    }
    /// Return in a field, Command-Return in a text area.
    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.edits.submit(f);
        self
    }
    /// Keys before the text gets them. Return true to keep one.
    pub fn on_key<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static,
    ) -> Self {
        self.edits.key(f);
        self
    }
    pub fn on_blur<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.edits.blur(f);
        self
    }
    /// Only the text, for a box that someone else draws. It fills the width it gets.
    pub(super) fn editor(self, t: &Theme) -> El {
        let mut raw = self
            .raw
            .color(t.foreground)
            .caret(t.foreground, t.primary)
            .placeholder(self.placeholder.clone(), t.muted_foreground);
        if self.focused && !self.picked.is_empty() && !self.secure {
            let picked = Span::new(self.picked.start, self.picked.end);
            raw = raw.spans(vec![picked.color(t.primary_foreground)]);
        }
        let one_line = self.area.is_none();
        raw = if one_line { raw.grow(1.).shrink().min_w(0.) } else { raw.w_full().wrap_anywhere() };
        let field = head::TextField::wrap(raw)
            .key(self.key)
            .multiline(!one_line)
            .label_opt(self.label)
            .description_opt(self.description)
            .placeholder_text(self.placeholder)
            .disabled(self.disabled)
            .invalid(self.invalid)
            .read_only(self.read_only)
            .required(self.required)
            .secure(self.secure)
            .with_edits(self.edits);
        match self.area {
            None => row().w_full().min_w(0.).clip_rounded(0.).child(field.build()),
            Some((_, most)) => {
                let field = field.return_inserts_newline(true).build();
                match most {
                    Some(n) => rune::auto_grow(field, 1, n),
                    None => field,
                }
            }
        }
    }
    pub fn build(self, t: &Theme) -> El {
        let (key, disabled) = (format!("{}-box", self.key), self.disabled);
        let (focused, invalid) = (self.focused && !disabled, self.invalid);
        let e = row().role("textbox").w_full().min_w(0.).px(12.);
        let e = match self.area {
            None => e.h(36.).center_y(),
            Some((min, _)) => e.min_h(min).py(8.).items_start(),
        };
        let e = shell(e.child(self.editor(t)), t, focused, invalid).key(key);
        if disabled { e.opacity(0.5) } else { e }
    }
}

pub struct FileInput {
    key: String,
    file: Option<String>,
    disabled: bool,
    invalid: bool,
    acts: head::Acts,
}
/// A field that holds a file. `file` is its name, and a press asks the app to open its own dialog.
pub fn file_input(key: impl Into<String>, file: Option<&str>) -> FileInput {
    FileInput {
        key: key.into(),
        file: file.map(Into::into),
        disabled: false,
        invalid: false,
        acts: head::Acts::new(),
    }
}
impl FileInput {
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let name = self.file.unwrap_or_else(|| "No file chosen".into());
        let say = |s: &str, w| text(s.to_owned()).font(text_sm(w)).color(t.foreground);
        let e = row().w_full().h(36.).px(12.).gap(4.).center_y();
        let e = e.child(say("Choose File", weight::MEDIUM));
        let e = e.child(say(&name, weight::REGULAR).truncate().shrink());
        let mut e = focus_ring(shell(e, t, false, self.invalid), t);
        if self.invalid {
            e = invalid_ring(e, t);
        }
        if self.disabled {
            e = e.opacity(0.5);
        }
        head::Button::new(e)
            .label(format!("Choose File, {name}"))
            .disabled(self.disabled)
            .with_acts(self.acts)
            .build()
            .key(self.key)
    }
}
