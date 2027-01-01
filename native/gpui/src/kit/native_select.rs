//! shadcn's NativeSelect. On the web the browser draws its list, which on a Mac is a system
//! menu: checks in front and wide rows. GPUI can't open that menu, so the kit draws it.
use super::*;
use gpui::{ElementId, SharedString};

/// A [`Select`] in this style. `placeholder` is what the web calls an option without value.
pub fn native_select<T: Clone + PartialEq + 'static>(id: impl Into<ElementId>) -> Select<T> {
    select(id).native()
}

/// An option of a [`native_select`], under its name on the web.
pub fn native_select_option<T>(value: T, label: impl Into<SharedString>) -> SelectOption<T> {
    select_option(value, label)
}
