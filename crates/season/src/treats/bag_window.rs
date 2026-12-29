//! The window of the bag (C# `TreatBagMenu`, `CookieBagMenu`): one card for each sweet, a click eats it.
use super::{plus::BAG_SIZE, Treats};
use crate::prelude::*;
use common::ui;

const CELL: f32 = 300.0;
const GAP: f32 = 24.0;
const PAD: f32 = 34.0;

pub(crate) fn toggle(t: &'static Treats) { if t.window().alive() { close(t) } else { open(t) } }
pub(crate) fn close(t: &'static Treats) {
    let root = t.window();
    if root.alive() { UObject::Destroy(root); }
    t.set_window(GameObject::NULL, 0);
}
pub(crate) fn tick(t: &'static Treats, meeting: bool) {
    if !t.window().alive() { return; }
    let Some(me) = now::me() else { return close(t) };
    let n = t.bag_count(me.PlayerId());
    if meeting || !common::net::alive(me) || n == 0 || Input::GetKeyDown(KeyCode::Escape) { return close(t); }
    if n != t.window_count() { open(t) }
}
fn open(t: &'static Treats) {
    close(t);
    t.step("Treats", || {
        let Some(me) = now::me() else { return };
        let pid = me.PlayerId();
        let n = t.bag_count(pid).min(BAG_SIZE);
        if n == 0 { return; }
        let german = de();
        let (title, line) = t.flavor.bag_texts(german);
        let wide = (PAD * 2.0 + n as f32 * CELL + (n as f32 - 1.0) * GAP).max(560.0);
        let root = ui::canvas("TreatBagMenu", 9400, true);
        t.set_window(root, n);
        ui::backdrop(root, move || close(t));
        let card = ui::center_panel(root, v2(wide, 470.0));
        let y = ui::title_at(card, title, 16.0, 34.0, t.flavor.color());
        ui::close_button(card, move || close(t));
        let x0 = (wide - (n as f32 * CELL + (n as f32 - 1.0) * GAP)) / 2.0;
        for i in 0..n {
            let kind = t.bag_kind(pid, i);
            let (cell, text) = ui::button_at(card, t.kind_name(kind), ui::TOP_LEFT, v2(x0 + i as f32 * (CELL + GAP), y - 20.0), v2(CELL, 300.0), ui::FIELD, 24.0, move || { t.request_bag_eat(i); close(t); });
            text.set_alignment(TextAlignmentOptions::Bottom);
            text.rectTransform().set_offsetMin(v2(8.0, 14.0));
            let picture = ui::image(cell, "Icon", super::fx::kind_sprite(t, kind), Color::WHITE);
            ui::place(picture.gameObject(), [v2(0.5, 1.0); 3], v2(0.0, -18.0), v2(210.0, 210.0));
            picture.set_preserveAspect(true);
            picture.set_raycastTarget(false);
        }
        ui::text(card, line, 18.0, ui::MUTED, v2(PAD, y - 340.0), v2(wide - 2.0 * PAD, 28.0));
    });
    if !t.window().alive() { close(t); }
}
