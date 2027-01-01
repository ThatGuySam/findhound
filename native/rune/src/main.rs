mod app;
mod gallery;
mod kit;
// GPUI shares this file and uses other parts of it.
#[allow(dead_code)]
#[path = "../../search.rs"]
mod search;
use app::Model;
use rune::{App, AppSpec, Titlebar};

fn main() {
    if search::Search::probe() {
        return;
    }
    let name = option_env!("FINDHOUND_NAME").unwrap_or("Findhound · Rune");
    let spec = AppSpec {
        min_size: Some((560., 320.)),
        // The Mac's own font, and Inter where there is none.
        families: if cfg!(target_os = "macos") { ("system-ui", "ui-monospace") } else { ("Inter", "ui-monospace") },
        setup: Some(app::setup),
        poll: Some(app::poll),
        on_key: Some(app::on_key),
        ..AppSpec::new(name, (760., 600.), Model::new, app::view)
    };
    App::new(spec)
        .titlebar(Titlebar::new(app::HEADER).traffic_lights(18., 19.))
        .standard_menus()
        .on_focus(app::on_focus)
        .run()
}
