//! Buttons that start a new chat with what was found: the app that is always first, the ones
//! used last, and the others in a menu. Nothing is sent. native/handoff.py opens the app.
use super::*;
use search::preview::BUTTONS;

/// Where the buttons are. Each place has its own keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Spot {
    Footer,
    Pane,
}
impl Spot {
    fn name(self) -> &'static str {
        if self == Spot::Footer { "ask" } else { "about" }
    }
    /// The button that opens the menu.
    pub fn more(self) -> String {
        format!("{}-more", self.name())
    }
}

impl Model {
    /// Something for another thread to call when it is done.
    pub(super) fn waker(&self) -> impl FnOnce() + Send + 'static {
        let wake = self.wake.clone();
        move || {
            if let Some(wake) = wake {
                wake()
            }
        }
    }
    pub(super) fn load_chat_apps(&mut self) {
        self.asking = Some(ChatApp::load(self.waker()));
    }
    /// Keep an app in the first place.
    pub(super) fn pin(&mut self, app: &ChatApp) {
        self.asking = Some(app.pin(self.waker()));
    }
    pub(super) fn start(&mut self, app: &ChatApp, background: &Background) {
        if self.starting.is_none() {
            let wake = self.waker();
            self.starting = Some((app.id.clone(), self.search.start_chat(app, background, wake)));
        }
    }
    /// True when there is something new to draw.
    pub(super) fn poll_chats(&mut self) -> bool {
        let listed = self.asking.as_ref().and_then(Task::poll);
        if listed.is_some() {
            self.asking = None;
        }
        let started = self.starting.as_ref().and_then(|(_, task)| task.poll());
        if started.is_some() {
            self.starting = None;
        }
        let new = listed.is_some() || started.is_some();
        for apps in [listed, started].into_iter().flatten().flatten() {
            self.apps = apps;
        }
        if new {
            // The list can hold an app that was installed a moment ago.
            self.icons.extend(icons("apps.txt", "apps.rgba"));
        }
        new
    }

    /// None while no app is known.
    pub(super) fn ask_buttons(&self, spot: Spot, background: &Background, t: &Skin) -> Option<El> {
        if self.apps.is_empty() {
            return None;
        }
        let label = if spot == Spot::Footer { "Ask" } else { "Ask about it in" };
        let label = text(label).font(t.detail()).color(t.quiet());
        let mut e = row().gap(1.).center_y().child(row().pr(4.).child(label));
        for (n, app) in self.apps.iter().take(BUTTONS).enumerate() {
            let busy = self.starting.as_ref().is_some_and(|(id, _)| *id == app.id);
            let face = if busy { t.spinner() } else { self.chat_icon(app, t) };
            let name = background.title(app);
            let help = if spot == Spot::Footer && n == 0 { format!("{name}  ⌘N") } else { name.clone() };
            let (chat, with) = (app.clone(), background.clone());
            let run = move |s: &mut Model, _: &mut Tx| s.start(&chat, &with);
            let key = format!("{}{n}", spot.name());
            e = e.child(face_button(&key, face, &name, false, self.starting.is_some(), t, run).help(help));
        }
        let open = self.menu == Some(Menu::Chats(spot));
        let with = background.clone();
        let more = move |s: &mut Model, _: &mut Tx| {
            s.asked = Some(with.clone());
            s.toggle_menu(Menu::Chats(spot))
        };
        let down = glyph(&lucide::CHEVRON_DOWN, t.pick(13., 16.), t.quiet());
        let button = face_button(&spot.more(), down, "More apps", open, false, t, more);
        // The rows that go along light up, so it is clear what is handed over.
        let with = background.clone();
        let e = e.child(if open { button } else { button.help("More apps") });
        let e = e.role("group").label(format!("New chat with {}", background.words()));
        Some(e.on_hover_change(move |s: &mut Model, on, _| s.reaching = on.then(|| with.clone())))
    }

    /// Two sides of one app have the same icon, so the one for code gets a mark.
    fn chat_icon(&self, app: &ChatApp, t: &Skin) -> El {
        let letter = || text(app.name.chars().take(1).collect::<String>()).font(t.detail()).color(t.quiet());
        let icon = self.picture(&app.icon).unwrap_or_else(|| row().center().size(24., 20.).child(letter()));
        if !app.code() {
            return icon;
        }
        let code = row().center().size(13., 9.).radius(3.).fill(Color::BLACK.alpha(0.75));
        let code = code.child(glyph(&lucide::CODE, 8., Color::WHITE));
        el().size(24., 20.).child(icon).child(code.absolute(12., 12.))
    }
}
