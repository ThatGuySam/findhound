use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(|_, _| "Not built yet".into_any_element(), cx)
}
