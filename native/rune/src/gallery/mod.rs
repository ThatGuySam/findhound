//! Every component of both kits on one page, opened with FINDHOUND_VIEW=kit.
//! FINDHOUND_GALLERY names the group to start on.
use crate::{Model, kit};
use kit::Look;
use rune::{Cx, El, ScrollSpec, col, row, text};

/// One component, or one state of it, with its name above.
pub struct Story {
    pub name: &'static str,
    pub show: El,
}
pub fn story(name: &'static str, show: El) -> Story {
    Story { name, show }
}
macro_rules! groups {
    ($($look:ident $id:ident $title:literal,)*) => {
        $(pub mod $id;)*
        #[derive(Default)]
        pub struct State {
            open: Option<&'static str>,
            $(pub $id: $id::Demo,)*
        }
        const GROUPS: &[(Look, &str, &str)] = &[$((Look::$look, stringify!($id), $title),)*];
        fn stories(
            s: &State, id: &str, dark: bool, cx: &mut Cx<Model>, layer: &mut Vec<El>,
        ) -> Vec<Story> {
            match id {
                $(stringify!($id) => {
                    let t = theme!($look, dark, cx);
                    $id::stories(&s.$id, &t, cx, layer)
                })*
                _ => vec![],
            }
        }
    };
}
macro_rules! theme {
    (Swift, $dark:expr, $cx:expr) => {
        kit::swift::Theme::new($dark, $cx.accent())
    };
    (Shadcn, $dark:expr, $cx:expr) => {
        kit::shadcn::Theme::new($dark)
    };
}
groups! {
    Shadcn actions "Buttons and badges",
    Shadcn forms "Forms",
    Shadcn overlays "Dialogs and popovers",
    Shadcn menus "Menus",
    Shadcn layout "Layout",
    Shadcn rich "Charts, calendar and chat",
    Swift swift_controls "Controls",
    Swift swift_containers "Containers and overlays",
}
/// The page for one kit: its groups on the left, the open group on the right.
pub fn page(s: &State, look: Look, dark: bool, cx: &mut Cx<Model>, layer: &mut Vec<El>) -> El {
    let asked = std::env::var("FINDHOUND_GALLERY").ok();
    let mine: Vec<_> = GROUPS.iter().filter(|g| g.0 == look).collect();
    let is = |id: Option<&str>| mine.iter().find(|g| Some(g.1) == id);
    let open = is(s.open).or_else(|| is(asked.as_deref())).unwrap_or(&mine[0]);
    let (paper, ink, quiet, over) = match look {
        Look::Swift => {
            let t = kit::swift::Theme::new(dark, cx.accent());
            (t.window, t.primary, t.secondary, t.picked)
        }
        Look::Shadcn => {
            let t = kit::shadcn::Theme::new(dark);
            (t.background, t.foreground, t.muted_foreground, t.accent)
        }
    };
    cx.foreground(ink);
    let small = kit::font(12., 16., 500.);
    let mut side = col().w(190.).h_full().px(8.).pt(60.).gap(2.);
    for g in &mine {
        let id = g.1;
        let on = id == open.1;
        let line = row().key(id).h(28.).px(8.).center_y().radius(6.);
        let line = if on { line.fill(over) } else { line };
        side = side.child(
            line.child(text(g.2).font(small).color(if on { ink } else { quiet }))
                .on_press(move |m: &mut Model| m.gallery.open = Some(id)),
        );
    }
    let mut list = col().key(open.1).grow(1.).min_w(0.).h_full().px(24.).pt(24.).pb(80.).gap(28.);
    for s in stories(s, open.1, dark, cx, layer) {
        let name = text(s.name).font(small).color(quiet);
        list = list.child(col().key(s.name).w_full().gap(10.).items_start().child(name).child(s.show));
    }
    let list = list.scroll(ScrollSpec { stick_bottom: false });
    row().w_full().h_full().fill(paper).child(side).child(list)
}
