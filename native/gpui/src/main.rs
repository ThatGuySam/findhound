mod app;
mod gallery;
mod kit;
// Rune shares this file and uses other parts of it.
#[allow(dead_code)]
#[path = "../../search.rs"]
mod search;
#[cfg(feature = "snap")]
mod snap;
use gpui::{
    App, Bounds, Entity, TitlebarOptions, Window, WindowBounds, WindowOptions, point, prelude::*,
    px, size,
};
use gpui_base::Root;
use kit::Kit;

/// Use the named look. FINDHOUND_KIT and FINDHOUND_LOOK (light or dark) win, for pictures.
fn show(name: &str, window: &Window, cx: &mut App) {
    let forced = std::env::var("FINDHOUND_KIT").unwrap_or_default();
    let name = if forced.is_empty() { name } else { &forced };
    let dark = match std::env::var("FINDHOUND_LOOK").as_deref() {
        Ok(look) => look == "dark",
        _ => kit::is_dark(window.appearance()),
    };
    kit::set(Kit::named(name), dark, cx)
}

/// The window's content. FINDHOUND_VIEW=kit shows every component instead of the app.
fn build(window: &mut Window, cx: &mut App) -> Entity<Root> {
    let mut data = search::Search::load();
    show(&data.kit(), window, cx);
    let gallery = std::env::var("FINDHOUND_VIEW").as_deref() == Ok("kit");
    let view: gpui::AnyView = if gallery {
        cx.new(|cx| gallery::Gallery::new(window, cx)).into()
    } else {
        cx.new(|cx| app::Findhound::new(data, window, cx)).into()
    };
    cx.new(|cx| Root::new(view, window, cx))
}

fn main() {
    if search::Search::probe() {
        return;
    }
    #[cfg(feature = "snap")]
    if let Ok(path) = std::env::var("FINDHOUND_SNAP") {
        assert_eq!(std::env::var("FINDHOUND_DEMO").unwrap(), "1");
        return snap::run(path, gpui_base::init, build);
    }
    // Without its window the app shows nothing, and a click in the Dock would not help.
    let app = gpui_platform::application()
        .with_assets(kit::Assets)
        .with_quit_mode(gpui::QuitMode::LastWindowClosed);
    app.run(|cx: &mut App| {
        gpui_base::init(cx);
        let bounds = Bounds::centered(None, size(px(760.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(560.), px(320.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Findhound · GPUI".into()),
                    appears_transparent: true,
                    // In the middle of the search row.
                    traffic_light_position: Some(point(px(20.), px(19.))),
                }),
                app_owns_titlebar_drag: true,
                ..Default::default()
            },
            |window, cx| {
                window
                    .observe_window_appearance(|window, cx| {
                        let kit = cx.global::<kit::Theme>().kit;
                        show(kit.pick("Swift", "shadcn"), window, cx)
                    })
                    .detach();
                build(window, cx)
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
