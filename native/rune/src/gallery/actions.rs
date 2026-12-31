use super::*;
use kit::lucide;
use kit::shadcn::{Theme, button::*};
#[derive(Default)]
pub struct Demo {
    pressed: usize,
}
pub fn stories(_d: &Demo, t: &Theme, _cx: &mut Cx<Model>, _layer: &mut Vec<El>) -> Vec<Story> {
    let line = || row().gap(12.).center_y();
    let kinds = [
        ("Default", Variant::Default),
        ("Destructive", Variant::Destructive),
        ("Outline", Variant::Outline),
        ("Secondary", Variant::Secondary),
        ("Ghost", Variant::Ghost),
        ("Link", Variant::Link),
    ];
    let press = |m: &mut Model, _: &mut rune::Tx| m.gallery.actions.pressed += 1;
    let variants = kinds.map(|(n, v)| button(n, n).variant(v).on_press(press).build(t));
    let sizes = [("xs", Size::Xs), ("sm", Size::Sm), ("default", Size::Default), ("lg", Size::Lg)];
    let sizes = sizes.map(|(n, s)| button(n, n).size(s).icon(&lucide::MAIL).build(t));
    vec![
        story("Button", line().children(variants)),
        story("Button, sizes", line().children(sizes)),
    ]
}
